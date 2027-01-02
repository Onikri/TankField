use serde::Deserialize;
use serde_json::Value;
use std::{env, fs, process::Command};

#[derive(Deserialize)]
struct ReplayCase {
    args: Vec<String>,
}

#[test]
#[ignore = "requires local Battle.net data and STORMREPLAY_STARTUP_FIXTURE"]
fn replay_startup_compiles_linked_scripts_and_enters_the_vm() {
    let path = env::var_os("STORMREPLAY_STARTUP_FIXTURE").expect("startup fixture path");
    let cases: Vec<ReplayCase> = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let batch = Command::new(env!("CARGO_BIN_EXE_stormreplay-startup"))
            .args(&case.args)
            .arg("--galaxy-diagnostics")
            .output()
            .unwrap();
        assert!(
            batch.status.success(),
            "{}",
            String::from_utf8_lossy(&batch.stderr)
        );
        let report: Value = serde_json::from_slice(&batch.stdout).unwrap();
        let batch = &report["startup"];
        let corpus = &batch["galaxyCorpus"];
        assert_eq!(batch["status"], "compiled", "{}", corpus["diagnostics"]);
        assert!(corpus["files"]
            .as_array()
            .is_some_and(|files| files.len() > 1));
        assert!(corpus["loweredFunctions"]
            .as_u64()
            .is_some_and(|n| n > 1000));
        assert_eq!(corpus["diagnostics"], serde_json::json!([]));

        let output = Command::new(env!("CARGO_BIN_EXE_stormreplay-startup"))
            .args(case.args)
            .args(["--through-loop", "58"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["status"], "blocked");
        assert!(
            matches!(
                report["phase"].as_str(),
                Some("galaxy runtime" | "gameplay tick")
            ),
            "{}",
            report["reason"],
        );
        let natives = report["observedNatives"].as_array().unwrap();
        assert!(natives.contains(&Value::from("DialogControlHookupStandard")));
        assert!(natives.contains(&Value::from("DialogControlLastCreated")));
        if report["verifiedReplayMap"] == true {
            assert!(natives.contains(&Value::from("UnitBehaviorAdd")));
            assert!(natives.contains(&Value::from("UnitGroup")));
            assert!(natives.contains(&Value::from("TriggerSendInstantEvent")));
            let applied = report["startupMutations"]["appliedBehaviors"]
                .as_array()
                .unwrap();
            assert!(natives.contains(&Value::from("UnitCreateEffectUnitWithSource")));
            let effect_applied = applied.iter().any(|unit| {
                unit["behaviors"]["HallOfStormsProtectionBuff"]
                    .as_array()
                    .is_some_and(|stacks| {
                        stacks.iter().any(|stack| {
                            stack["duration"] == 6 * 4096
                                && stack["flags"]["Invulnerable"] == true
                                && stack["flags"]["SuppressCollision"] == true
                        })
                    })
            });
            assert!(effect_applied, "{}", report["reason"]);
        }
        assert_eq!(report["completedThrough"], 0);
        assert_eq!(report["loop"], 1);
        assert!(report["reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()));
        assert!(report.get("grid_crc").is_none());
        assert!(report.get("words").is_none());
    }
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
