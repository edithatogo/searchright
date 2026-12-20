#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {openCatalog} from '../lib/catalog.mjs'
import {reference} from '../lib/benchmark.mjs'
import {challenge} from '../lib/challenge.mjs'
const db=openCatalog()
try{
  const c=challenge(reference(db))
  console.log(JSON.stringify(c,null,2))
  if(c.unseededFlags||c.detected!==c.mutations)process.exitCode=1
}finally{db.close()}
