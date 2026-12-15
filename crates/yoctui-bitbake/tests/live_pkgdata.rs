use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    path::PathBuf,
};

use yoctui_bitbake::{
    CapabilityProbeContext, CapabilityProbeRunner, CapabilityResolver, PackageDataAdapter,
};
use yoctui_model::{
    AuthoritativeValue, CapabilityCatalog, CapabilityId, CapabilityToolId,
    DaemonCompatibilitySnapshot, IdentityAuthority, PackageInventoryRequest, ToolIdentity,
    YoctoEnvironmentIdentity,
};

#[tokio::test]
#[ignore = "requires an initialized shell, YOCTUI_LIVE_BUILD_DIR and YOCTUI_LIVE_PKGDATA_DIR"]
async fn pkgdata_adapter_live_smoke() {
    let build =
        PathBuf::from(env::var_os("YOCTUI_LIVE_BUILD_DIR").expect("set YOCTUI_LIVE_BUILD_DIR"))
            .canonicalize()
            .expect("resolve the initialized build directory");
    let pkgdata = env::var_os("YOCTUI_LIVE_PKGDATA_DIR")
        .or_else(|| env::var_os("PKGDATA_DIR"))
        .map(PathBuf::from)
        .expect("set YOCTUI_LIVE_PKGDATA_DIR to BitBake's machine-specific PKGDATA_DIR")
        .canonicalize()
        .expect("resolve the generated package directory");
    assert!(
        pkgdata.join("runtime").is_dir(),
        "missing runtime data in {}",
        pkgdata.display()
    );
    let tool = CapabilityToolId::OePkgdataUtil;
    let executable = env::split_paths(&env::var_os("PATH").expect("initialized PATH"))
        .filter(|path| path.is_absolute())
        .map(|path| path.join(tool.executable_name()))
        .find(|path| path.is_file())
        .expect("oe-pkgdata-util must be on the initialized PATH")
        .canonicalize()
        .unwrap();
    let identity = YoctoEnvironmentIdentity {
        build_directory: AuthoritativeValue::detected(
            build.clone(),
            IdentityAuthority::InitializedEnvironment,
        ),
        available_tools: AuthoritativeValue::detected(
            vec![ToolIdentity {
                id: tool.executable_name().into(),
                executable: executable.clone(),
                version: None,
            }],
            IdentityAuthority::ExecutableProbe,
        ),
        ..Default::default()
    };
    // Exercise the production inventory probes. An absent snapshot is a
    // deliberate refusal, even when a valid pkgdata directory exists.
    let context = CapabilityProbeContext::new(
        identity.clone(),
        build.clone(),
        BTreeMap::from([(tool, executable)]),
        [
            "PATH",
            "PYTHONPATH",
            "PYTHONDONTWRITEBYTECODE",
            "HOME",
            "LANG",
            "LC_ALL",
            "BUILDDIR",
            "OEROOT",
            "BITBAKEDIR",
        ]
        .into_iter()
        .filter_map(|key| env::var(key).ok().map(|value| (key.to_string(), value)))
        .collect(),
        None,
        None,
        None,
        None,
        Some(BTreeSet::from(["pkgdata".into()])),
        None,
    )
    .unwrap();
    let catalog = CapabilityCatalog::builtin();
    let runner = CapabilityProbeRunner::default().with_command_cache();
    let mut observations = BTreeMap::new();
    for entry in &catalog.entries {
        if matches!(
            entry.id,
            CapabilityId::PkgDataGenerated
                | CapabilityId::PkgDataListPackages
                | CapabilityId::PkgDataPackageInfo
        ) {
            let mut results = Vec::new();
            for probe in &entry.probes {
                results.push(runner.probe(&context, probe).await);
            }
            observations.insert(entry.id, results);
        }
    }
    let resolved = CapabilityResolver::default()
        .resolve_snapshot(1, identity, &catalog, &observations)
        .unwrap();
    let authority = DaemonCompatibilitySnapshot {
        snapshot: resolved.snapshot,
        implementations: resolved.implementations,
    };
    let response = PackageDataAdapter::new(build)
        .with_pkgdata_dir(pkgdata)
        .with_compatibility(authority, 1)
        .unwrap()
        .inventory(PackageInventoryRequest { generation: 1 })
        .await
        .expect("real oe-pkgdata-util inventory query must succeed");
    assert!(
        !response.packages.is_empty(),
        "real generated pkgdata must expose at least one runtime package"
    );
    for package in &response.packages {
        package
            .identity
            .validate()
            .expect("live package identities must be typed and valid");
    }
    println!("validated {} package identities", response.packages.len());
}
