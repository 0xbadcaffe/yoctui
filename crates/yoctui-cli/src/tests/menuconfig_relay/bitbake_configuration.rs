use super::*;

#[test]
fn relay_configuration_roundtrips_through_real_bitbake_parser_when_available() {
    // Optional live check; ordinary CI does not have a Yocto checkout.
    let Some(library) = std::env::var_os("YOCTUI_TEST_BITBAKE_LIB") else {
        return;
    };
    let runtime = tempfile::tempdir().unwrap();
    let socket = runtime.path().join("relay.sock");
    let mut environment = std::collections::BTreeMap::new();
    configure_environment(
        &mut environment,
        Path::new("/opt/Roy's tools/yoctui"),
        &socket,
    );
    let config = configuration::create(&environment, &socket).unwrap();
    let output = Command::new("python3")
        .env("PYTHONPATH", library)
        .args([
            "-c",
            r#"import bb, bb.data, bb.parse, sys
d = bb.data.init()
d.setVar('TOPDIR', sys.argv[3])
d.setVar('BBPATH', sys.argv[3])
d.setVar('PATH', 'unchanged-host-path')
d.setVar('OVERRIDES', 'task-devshell')
bb.parse.handle(sys.argv[1], d)
assert d.getVar('OE_TERMINAL') == 'custom'
assert d.getVar('OE_TERMINAL_CUSTOMCMD') == sys.argv[2]
assert d.getVar('BB_NUMBER_PARSE_THREADS') == '2'
assert 'gnu-hosttools:' in d.getVar('PATH')
assert d.getVar('PATH').endswith('unchanged-host-path')
assert d.getVar('HOSTTOOLS_DIR') is None

keys = ('BB_NUMBER_THREADS', 'BB_NUMBER_PARSE_THREADS', 'PARALLEL_MAKE')
for before, expected in [
    (('1', '1', '-j 1'), ('1', '1', '-j1')),
    (('1', '8', '-j8'), ('1', '1', '-j1')),
    (('4', '1', '-j1 -l2'), ('2', '1', '-j1 -l2')),
    (('8', '8', '--jobs=8 -l4'), ('2', '2', '-j2 -l4')),
    (('8', '8', ''), ('2', '2', '')),
]:
    local = bb.data.init()
    local.setVar('TOPDIR', sys.argv[3])
    local.setVar('BBPATH', sys.argv[3])
    for key, value in zip(keys, before):
        local.setVar(key, value)
    bb.parse.handle(sys.argv[1], local)
    actual = tuple(local.getVar(key) for key in keys)
    assert actual == expected, (before, actual, expected)
"#,
        ])
        .arg(&config)
        .arg(&environment["OE_TERMINAL_CUSTOMCMD"])
        .arg(runtime.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "real BitBake parser rejected relay configuration: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
