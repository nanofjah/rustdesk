import 'package:flutter/material.dart';

/// AbcInfo : bandeau "Une nouvelle version est disponible" + "Mettre a jour".
class AbcUpdateBanner extends StatelessWidget {
  final String text;
  final String buttonText;
  final VoidCallback onUpdate;
  final VoidCallback onClose;

  const AbcUpdateBanner({
    Key? key,
    required this.text,
    required this.buttonText,
    required this.onUpdate,
    required this.onClose,
  }) : super(key: key);

  static const _amber = Color(0xFFFFB300);
  static const _navy = Color(0xFF0F172A);

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      color: _amber,
      margin: const EdgeInsets.only(bottom: 10),
      padding: const EdgeInsets.fromLTRB(20, 8, 6, 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  text,
                  style: const TextStyle(
                      color: _navy, fontWeight: FontWeight.bold, fontSize: 13),
                ),
              ),
              InkWell(
                onTap: onClose,
                child: const Padding(
                  padding: EdgeInsets.all(6),
                  child: Icon(Icons.close, color: _navy, size: 16),
                ),
              ),
            ],
          ),
          const SizedBox(height: 4),
          Padding(
            padding: const EdgeInsets.only(right: 14),
            child: SizedBox(
              width: double.infinity,
              height: 34,
              child: TextButton(
                onPressed: onUpdate,
                style: TextButton.styleFrom(
                  backgroundColor: _navy,
                  foregroundColor: _amber,
                  shape: const RoundedRectangleBorder(),
                ),
                child: Text(buttonText,
                    style: const TextStyle(
                        color: _amber,
                        fontWeight: FontWeight.bold,
                        fontSize: 14)),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
