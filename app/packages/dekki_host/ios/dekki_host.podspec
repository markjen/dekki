#
# To learn more about a Podspec see http://guides.cocoapods.org/syntax/podspec.html.
# Run `pod lib lint dekki_host.podspec` to validate before publishing.
#
Pod::Spec.new do |s|
  s.name             = 'dekki_host'
  s.version          = '0.1.0'
  s.summary          = 'Embeds the Dekki local host in the Flutter app (dart:ffi).'
  s.description      = <<-DESC
Embeds the Dekki local host (crates/host) in the Flutter app through a
narrow C ABI (crates/ffi), so a phone can host a local table.
                       DESC
  s.homepage         = 'https://github.com/markjen/dekki'
  # The repo has no LICENSE file yet; add s.license here when it gains one.
  s.author           = { 'Dekki' => 'https://github.com/markjen/dekki' }
  s.source           = { :path => '.' }
  s.source_files = 'dekki_host/Sources/dekki_host/**/*'
  s.dependency 'Flutter'
  s.platform = :ios, '15.0'

  # Flutter.framework does not contain a i386 slice.
  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES', 'EXCLUDED_ARCHS[sdk=iphonesimulator*]' => 'i386' }
  s.swift_version = '5.0'

  # The Rust FFI is built into DekkiFfi.xcframework by
  # scripts/build-ios-ffi.sh, next to this manifest
  # (`dekki_host/DekkiFfi.xcframework`). The plain `flutter-ios` CI
  # job has no Rust toolchain, so the framework is only vendored when
  # the file exists: without it the Dart side still builds (the iOS
  # loader uses DynamicLibrary.process, which resolves the symbols at
  # runtime), and the mobile-native workflow builds the app with the
  # framework. (This app integrates plugins through Swift Package
  # Manager, so the vendoring that matters is the conditional
  # binaryTarget in `dekki_host/Package.swift`; this podspec entry is
  # for CocoaPods consumers.)
  if File.exist?(File.expand_path('dekki_host/DekkiFfi.xcframework', __dir__))
    s.vendored_frameworks = 'dekki_host/DekkiFfi.xcframework'
  end

  s.resource_bundles = {'dekki_host_privacy' => ['dekki_host/Sources/dekki_host/PrivacyInfo.xcprivacy']}
end
