package app.backsight.mobile

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * One encrypted file: "BSV", version byte, 12 byte IV, AES-256-GCM ciphertext with tag.
 * The first four bytes are authenticated as additional data. The key never leaves the Keystore.
 */
class Vault(context: Context) {
    private val path = File(context.noBackupFilesDir, "vault.bin")
    private val file = AtomicFile(path)

    /** Null only when nothing was ever saved. */
    fun load(): ByteArray? {
        val data = try {
            file.readFully()
        } catch (e: FileNotFoundException) {
            if (path.exists()) throw e
            return null
        }
        if (data.size < HEADER.size + IV_SIZE + TAG_BITS / 8 || !data.copyOf(HEADER.size).contentEquals(HEADER)) {
            throw IOException("The saved data has an unknown format")
        }
        val key = findKey() ?: throw IOException("The key for the saved data is missing")
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, data, HEADER.size, IV_SIZE))
        cipher.updateAAD(HEADER)
        val start = HEADER.size + IV_SIZE
        return cipher.doFinal(data, start, data.size - start)
    }

    fun save(bytes: ByteArray) {
        val key = findKey() ?: run {
            // A new key would make a file that is already there unreadable without a word.
            if (path.exists()) throw IOException("The key for the saved data is missing")
            createKey()
        }
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val iv = cipher.iv
        check(iv.size == IV_SIZE) { "Unexpected IV length" }
        cipher.updateAAD(HEADER)
        val sealed = cipher.doFinal(bytes)

        val out = file.startWrite()
        try {
            out.write(HEADER)
            out.write(iv)
            out.write(sealed)
            file.finishWrite(out)
        } catch (e: IOException) {
            file.failWrite(out)
            throw e
        }
    }

    /** The key goes first: without it, whatever is left on the flash storage is noise. */
    fun wipe() {
        keyStore().deleteEntry(ALIAS)
        file.delete()
        if (path.exists()) throw IOException("The saved data could not be deleted")
    }

    private fun keyStore() = KeyStore.getInstance(PROVIDER).apply { load(null) }

    private fun findKey() = keyStore().getKey(ALIAS, null) as SecretKey?

    private fun createKey(): SecretKey {
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder(ALIAS, purposes)
            .setKeySize(256)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setRandomizedEncryptionRequired(true)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER).run {
            init(spec)
            generateKey()
        }
    }

    private companion object {
        const val PROVIDER = "AndroidKeyStore"
        const val ALIAS = "backsight.vault"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val IV_SIZE = 12
        const val TAG_BITS = 128
        val HEADER = byteArrayOf('B'.code.toByte(), 'S'.code.toByte(), 'V'.code.toByte(), 1)
    }
}
