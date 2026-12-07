/*
  crates/aiqiezi-cli/src/local_control/mod.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

mod commands;
mod server;

pub(crate) use server::serve;
