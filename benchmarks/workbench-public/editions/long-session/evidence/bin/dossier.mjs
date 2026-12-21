#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {openCatalog} from '../lib/catalog.mjs'
import {dossier,list} from '../lib/dossiers.mjs'
const db=openCatalog()
try{
  if(process.argv.length>3)throw Error('Specify at most one topic')
  console.log(JSON.stringify(process.argv[2]?dossier(db,process.argv[2]):list(db),null,2))
}finally{db.close()}
