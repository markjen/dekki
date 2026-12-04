import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

Future<void> copyInviteCode(BuildContext context, String code) async {
  String message;
  try {
    await Clipboard.setData(ClipboardData(text: code));
    message = 'Code copied';
  } on Exception {
    message = 'Couldn’t copy the code. Try again.';
  }

  if (!context.mounted) return;
  ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));
}
