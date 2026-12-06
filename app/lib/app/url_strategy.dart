import 'package:flutter_web_plugins/url_strategy.dart';

/// Makes the web app read its route from the URL path (#539).
///
/// Share links and QR codes are `https://play.<host>/j/<code>`. Flutter
/// web defaults to the hash strategy, which reads the route from the
/// `#` fragment and ignores the path, so a `/j/<code>` link opened Home
/// instead of the join screen. Firebase Hosting rewrites every path to
/// `index.html` and the build keeps the default absolute base href
/// (`/`), so path routes load correctly. On mobile and desktop this is
/// a no-op. Call it once, before `runApp`.
void configureUrlStrategy() => usePathUrlStrategy();
