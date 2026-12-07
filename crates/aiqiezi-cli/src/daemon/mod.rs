/*
  crates/aiqiezi-cli/src/daemon/mod.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

pub(crate) mod backend;
mod runner;

pub(crate) use runner::{run, AppState};
