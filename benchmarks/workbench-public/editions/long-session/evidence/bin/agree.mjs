#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {agreement} from '../lib/agreement.mjs'
const paths=process.argv.slice(2)
if(paths.length!==2)throw Error('Usage  node bin/agree.mjs direct.json observed.json')
console.log(JSON.stringify(agreement(...paths.map(p=>JSON.parse(readFileSync(p,'utf8')))),null,2))
