#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {validate} from '../lib/export.mjs'
import {diff} from '../lib/diff.mjs'
const dirs=process.argv.slice(2)
if(dirs.length!==2)throw Error('Usage  node bin/diff.mjs OLD_EXPORT NEW_EXPORT')
const [a,b]=dirs.map(dir=>{
  validate(dir)
  return JSON.parse(readFileSync(join(dir,'records.json'),'utf8'))
})
console.log(JSON.stringify(diff(a,b),null,2))
