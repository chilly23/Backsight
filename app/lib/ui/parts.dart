import 'package:flutter/material.dart';

import 'icons.dart';
import 'theme.dart';

/// Something that can be pressed: dims while held, shows keyboard focus.
class Press extends StatefulWidget {
  const Press({super.key, required this.onTap, required this.child, this.label, this.selected, this.radius = 12});
  final VoidCallback? onTap;
  final Widget child;
  final String? label;
  final bool? selected;
  final double radius;

  @override
  State<Press> createState() => _PressState();
}

class _PressState extends State<Press> {
  bool _down = false;
  bool _focused = false;

  void _set(bool down) => setState(() => _down = down);

  @override
  Widget build(BuildContext context) {
    final tap = widget.onTap;
    return MergeSemantics(
      child: Semantics(
        button: true,
        enabled: tap != null,
        selected: widget.selected,
        label: widget.label,
        excludeSemantics: widget.label != null,
        onTap: tap,
        child: FocusableActionDetector(
          includeFocusSemantics: false,
          enabled: tap != null,
          onShowFocusHighlight: (v) => setState(() => _focused = v),
          actions: {ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) => tap?.call())},
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: tap,
            onTapDown: tap == null ? null : (_) => _set(true),
            onTapUp: tap == null ? null : (_) => _set(false),
            onTapCancel: tap == null ? null : () => _set(false),
            child: DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(widget.radius),
                border: _focused ? Border.all(color: Palette.of(context).ink, width: 2) : null,
              ),
              child: AnimatedOpacity(
                duration: const Duration(milliseconds: 90),
                opacity: _down ? 0.55 : 1,
                child: widget.child,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The largest text on a screen. It is already big, so it grows less than the
/// rest when the user asks for larger text, and words stay whole.
class Statement extends StatelessWidget {
  const Statement(this.text, {super.key, this.color, this.align});
  final String text;
  final Color? color;
  final TextAlign? align;

  @override
  Widget build(BuildContext context) => Semantics(
    header: true,
    child: MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.3,
      child: Text(
        text,
        textAlign: align,
        style: Type.statement.copyWith(color: color),
      ),
    ),
  );
}

/// Two buttons of the same size next to each other. They stack when the text
/// is set too large to fit side by side.
class Pair extends StatelessWidget {
  const Pair(this.first, this.second, {super.key});
  final Widget first;
  final Widget second;

  @override
  Widget build(BuildContext context) {
    if (MediaQuery.textScalerOf(context).scale(1) > 1.4) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [first, const SizedBox(height: 12), second],
      );
    }
    return IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Expanded(child: first),
          const SizedBox(width: 12),
          Expanded(child: second),
        ],
      ),
    );
  }
}

enum Tone { main, plain, alarm }

class Button extends StatelessWidget {
  const Button(this.text, {super.key, required this.onTap, this.tone = Tone.plain, this.sign, this.tall = false});
  final String text;
  final VoidCallback? onTap;
  final Tone tone;
  final Sign? sign;
  final bool tall;

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    final (fill, ink) = switch (tone) {
      Tone.main => (Palette.yellow, Palette.onYellow),
      Tone.plain => (p.raised, p.ink),
      Tone.alarm => (p.alarm, p.onAlarm),
    };
    return Opacity(
      opacity: onTap == null ? 0.45 : 1,
      child: Press(
        onTap: onTap,
        child: Container(
          constraints: BoxConstraints(minHeight: tall ? 72 : 56),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          decoration: BoxDecoration(color: fill, borderRadius: BorderRadius.circular(12)),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              if (sign != null) ...[SignIcon(sign!, color: ink), const SizedBox(width: 12)],
              Flexible(
                child: Text(
                  text,
                  textAlign: TextAlign.center,
                  style: (tall ? Type.heading : Type.strong).copyWith(color: ink),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// A full-width line in a list: sign, title, detail, something at the end.
class Line extends StatelessWidget {
  const Line({
    super.key,
    required this.title,
    this.detail,
    this.sign,
    this.end,
    this.action,
    this.onTap,
    this.color,
    this.selected,
  });
  final String title;
  final String? detail;
  final Sign? sign;
  final Widget? end;

  /// A control of its own at the end of the line.
  final Widget? action;
  final VoidCallback? onTap;
  final Color? color;
  final bool? selected;

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    final row = Container(
      constraints: const BoxConstraints(minHeight: 64),
      padding: const EdgeInsets.symmetric(vertical: 12),
      child: Row(
        children: [
          if (sign != null) ...[SignIcon(sign!, color: color ?? p.ink), const SizedBox(width: 16)],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: Type.strong.copyWith(color: color ?? p.ink),
                ),
                if (detail != null) Text(detail!, style: Type.body.copyWith(color: p.soft)),
              ],
            ),
          ),
          if (end != null) ...[const SizedBox(width: 12), end!],
        ],
      ),
    );
    final main = onTap == null ? MergeSemantics(child: row) : Press(onTap: onTap, selected: selected, child: row);
    return action == null
        ? main
        : Row(
            children: [
              Expanded(child: main),
              action!,
            ],
          );
  }
}

class Toggle extends StatelessWidget {
  const Toggle({super.key, required this.title, this.detail, required this.on, required this.onChanged});
  final String title;
  final String? detail;
  final bool on;
  final ValueChanged<bool>? onChanged;

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    return MergeSemantics(
      child: Semantics(
        toggled: on,
        child: Line(
          title: title,
          detail: detail,
          onTap: onChanged == null ? null : () => onChanged!(!on),
          end: AnimatedContainer(
            duration: const Duration(milliseconds: 140),
            width: 52,
            height: 32,
            padding: const EdgeInsets.all(4),
            alignment: on ? Alignment.centerRight : Alignment.centerLeft,
            decoration: BoxDecoration(color: on ? Palette.yellow : p.raised, borderRadius: BorderRadius.circular(16)),
            child: Container(
              width: 24,
              height: 24,
              decoration: BoxDecoration(color: on ? Palette.onYellow : p.soft, shape: BoxShape.circle),
            ),
          ),
        ),
      ),
    );
  }
}

/// One choice out of a few, side by side.
class Choice<T> extends StatelessWidget {
  const Choice({super.key, required this.options, required this.value, required this.onChanged});
  final Map<T, String> options;
  final T value;
  final ValueChanged<T> onChanged;

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: [
          for (final o in options.entries)
            Padding(
              padding: const EdgeInsets.only(right: 8),
              child: Press(
                onTap: () => onChanged(o.key),
                selected: o.key == value,
                radius: 10,
                child: Container(
                  constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
                  padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
                  decoration: BoxDecoration(
                    color: o.key == value ? p.ink : p.raised,
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: Text(o.value, style: Type.strong.copyWith(color: o.key == value ? p.ground : p.ink)),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class Heading extends StatelessWidget {
  const Heading(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 32, bottom: 8),
    child: Semantics(header: true, child: Text(text, style: Type.heading)),
  );
}

/// A screen opened on top of the tabs.
class Page extends StatelessWidget {
  const Page({super.key, required this.children, this.title, this.bottom});
  final String? title;
  final List<Widget> children;
  final Widget? bottom;

  static Future<void> open(BuildContext context, Widget page) => Navigator.of(context).push(
    PageRouteBuilder<void>(
      transitionDuration: const Duration(milliseconds: 180),
      reverseTransitionDuration: const Duration(milliseconds: 140),
      pageBuilder: (_, _, _) => page,
      transitionsBuilder: (context, a, _, child) {
        if (MediaQuery.disableAnimationsOf(context)) return child;
        final eased = CurveTween(curve: Curves.easeOutCubic).animate(a);
        return FadeTransition(
          opacity: eased,
          child: SlideTransition(
            position: Tween(begin: const Offset(0.06, 0), end: Offset.zero).animate(eased),
            child: child,
          ),
        );
      },
    ),
  );

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 640),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Align(
                  alignment: Alignment.centerLeft,
                  child: Padding(
                    padding: const EdgeInsets.fromLTRB(8, 4, 8, 4),
                    child: Press(
                      label: 'Back',
                      onTap: () => Navigator.of(context).maybePop(),
                      child: SizedBox.square(
                        dimension: 48,
                        child: Center(child: SignIcon(Sign.back, color: p.ink)),
                      ),
                    ),
                  ),
                ),
                Expanded(
                  child: ListView(
                    padding: const EdgeInsets.fromLTRB(24, 4, 24, 32),
                    children: [
                      if (title != null)
                        Padding(
                          padding: const EdgeInsets.only(bottom: 16),
                          child: Semantics(header: true, child: Text(title!, style: Type.title)),
                        ),
                      ...children,
                    ],
                  ),
                ),
                if (bottom != null) Padding(padding: const EdgeInsets.fromLTRB(24, 8, 24, 16), child: bottom),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

Future<T?> showPanel<T>(BuildContext context, {required String title, String? text, required List<Widget> children}) {
  final p = Palette.of(context);
  return showModalBottomSheet<T>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    backgroundColor: p.surface,
    barrierColor: const Color(0x99000000),
    elevation: 0,
    shape: const RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(20))),
    builder: (context) => SingleChildScrollView(
      padding: EdgeInsets.fromLTRB(24, 28, 24, 24 + MediaQuery.viewInsetsOf(context).bottom),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(header: true, child: Text(title, style: Type.title)),
          if (text != null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text(text, style: Type.body),
            ),
          const SizedBox(height: 24),
          for (final (i, c) in children.indexed) ...[if (i > 0) const SizedBox(height: 12), c],
        ],
      ),
    ),
  );
}

Future<bool> confirm(
  BuildContext context, {
  required String title,
  required String text,
  required String action,
  bool alarm = true,
}) async =>
    await showPanel<bool>(
      context,
      title: title,
      text: text,
      children: [
        Builder(
          builder: (context) =>
              Button(action, tone: alarm ? Tone.alarm : Tone.main, onTap: () => Navigator.pop(context, true)),
        ),
        Builder(builder: (context) => Button('Cancel', onTap: () => Navigator.pop(context, false))),
      ],
    ) ??
    false;

class Entry extends StatelessWidget {
  const Entry({
    super.key,
    required this.label,
    required this.controller,
    this.keyboard,
    this.autofocus = false,
    this.onChanged,
  });
  final String label;
  final TextEditingController controller;
  final TextInputType? keyboard;
  final bool autofocus;
  final ValueChanged<String>? onChanged;

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    OutlineInputBorder edge(Color c, double w) => OutlineInputBorder(
      borderRadius: BorderRadius.circular(10),
      borderSide: BorderSide(color: c, width: w),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        ExcludeSemantics(child: Text(label, style: Type.strong)),
        const SizedBox(height: 8),
        Semantics(
          label: label,
          child: TextField(
            controller: controller,
            keyboardType: keyboard,
            autofocus: autofocus,
            maxLength: 40,
            onChanged: onChanged,
            style: Type.body.copyWith(color: p.ink),
            decoration: InputDecoration(
              counterText: '',
              filled: true,
              fillColor: p.ground,
              contentPadding: const EdgeInsets.all(16),
              enabledBorder: edge(p.soft, 1),
              focusedBorder: edge(p.ink, 2),
            ),
          ),
        ),
      ],
    );
  }
}
