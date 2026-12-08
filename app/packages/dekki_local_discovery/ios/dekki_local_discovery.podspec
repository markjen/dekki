Pod::Spec.new do |s|
  s.name             = 'dekki_local_discovery'
  s.version          = '0.1.0'
  s.summary          = 'Browses the local network for Dekki hosts with NWBrowser.'
  s.description      = <<-DESC
Browses DNS-SD (`_dekki._tcp`) with the platform's own service discovery
and streams resolved hosts to Dart.
                       DESC
  s.homepage         = 'https://github.com/markjen/dekki'
  # The repo has no LICENSE file yet; add s.license here when it gains one.
  s.author           = { 'Dekki' => 'https://github.com/markjen/dekki' }
  s.source           = { :path => '.' }
  s.source_files = 'dekki_local_discovery/Sources/dekki_local_discovery/**/*.swift'
  s.dependency 'Flutter'
  s.platform = :ios, '15.0'
  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES', 'EXCLUDED_ARCHS[sdk=iphonesimulator*]' => 'i386' }
  s.swift_version = '5.0'
end
