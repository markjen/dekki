import 'package:material_ui/material_ui.dart';

Route<void>? buildInviteRoute(RouteSettings settings) {
  final uri = Uri.tryParse(settings.name ?? '');
  final segments = uri?.pathSegments;
  if (segments == null || segments.length != 2 || segments.first != 'j') {
    return null;
  }
  return MaterialPageRoute<void>(
    settings: settings,
    builder: (context) => JoinPage(initialCode: segments.last),
  );
}

String? _normalizeInviteCode(String input) {
  final code = input
      .toUpperCase()
      .replaceAll(RegExp(r'[\s-]'), '')
      .replaceAll('O', '0')
      .replaceAll(RegExp(r'[IL]'), '1');
  if (!RegExp(r'^[0-9A-HJKMNP-TV-Z]{8}$').hasMatch(code)) return null;
  return '${code.substring(0, 4)}-${code.substring(4)}';
}

class JoinPage extends StatefulWidget {
  const JoinPage({this.initialCode, super.key});

  final String? initialCode;

  @override
  State<JoinPage> createState() => _JoinPageState();
}

class _JoinPageState extends State<JoinPage> {
  late final TextEditingController _controller;
  String? _previewCode;
  bool _invalid = false;

  @override
  void initState() {
    super.initState();
    final initialCode = widget.initialCode;
    _previewCode = initialCode == null
        ? null
        : _normalizeInviteCode(initialCode);
    _controller = TextEditingController(text: _previewCode ?? initialCode);
    _invalid = initialCode != null && _previewCode == null;
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _showPreview() {
    final code = _normalizeInviteCode(_controller.text);
    setState(() {
      _previewCode = code;
      _invalid = code == null;
      if (code != null) _controller.text = code;
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Join table')),
      body: Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 480),
          child: ListView(
            padding: const EdgeInsets.all(24),
            shrinkWrap: true,
            children: [
              TextField(
                controller: _controller,
                decoration: InputDecoration(
                  labelText: 'Invite code',
                  hintText: 'ABCD-EFGH',
                  errorText: _invalid
                      ? 'Enter an 8-character invite code.'
                      : null,
                ),
                textCapitalization: TextCapitalization.characters,
                onChanged: (_) {
                  if (_previewCode != null || _invalid) {
                    setState(() {
                      _previewCode = null;
                      _invalid = false;
                    });
                  }
                },
                onSubmitted: (_) => _showPreview(),
              ),
              const SizedBox(height: 16),
              if (_previewCode case final code?)
                Card(
                  child: ListTile(
                    leading: const Icon(Icons.link),
                    title: Text(code),
                    subtitle: const Text('Table details are unavailable.'),
                  ),
                )
              else
                FilledButton(
                  onPressed: _showPreview,
                  child: const Text('Preview invite'),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
