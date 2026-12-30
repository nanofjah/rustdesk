import 'package:flutter/material.dart';

/// AbcInfo : ligne discrete "Version x.y.z disponible · Mettre a jour".
class AbcUpdateBanner extends StatelessWidget {
  final String text;
  final String buttonText;
  final VoidCallback onUpdate;

  const AbcUpdateBanner({
    Key? key,
    required this.text,
    required this.buttonText,
    required this.onUpdate,
  }) : super(key: key);

  static const _amber = Color(0xFFFFB300);
  static const _muted = Color(0xFF94A3B8);

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 2),
      child: Wrap(
        alignment: WrapAlignment.center,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          Text('$text · ',
              style: const TextStyle(color: _muted, fontSize: 12)),
          InkWell(
            onTap: onUpdate,
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 4),
              child: Text(
                buttonText,
                style: const TextStyle(
                    color: _amber,
                    fontSize: 12,
                    decoration: TextDecoration.underline,
                    decorationColor: _amber),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
