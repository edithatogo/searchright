#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {compare,tippingPoint,compatible} from './lib/risks.mjs'
import {checkScope} from './lib/scope.mjs'
import {auditPair,rates,scenarios} from './lib/transport.mjs'
const usage=['risks file.json','counts denominator rounded_percent','rates file.json','pair file.json','scope file.json']
function run(cmd,...args){
 if(cmd==='help'||!cmd)return usage
 if(cmd==='counts'){
   assert.equal(args.length,2)
   return {compatible:compatible(Number(args[0]),args[1]),assumption:'Half-up rounding of unadjusted binary percentages only.'}
 }
 assert.ok(['risks','scope','rates','pair'].includes(cmd)&&args.length===1,'Use node audit.mjs help')
 const x=JSON.parse(readFileSync(args[0]))
 switch(cmd){
   case 'risks':return {...compare(x),tippingPoint:tippingPoint(x)}
   case 'scope':return checkScope(x)
   case 'rates':return {...rates(x),scenarios:scenarios(x)}
   case 'pair':assert.equal(x.length,2);return auditPair(...x)
 }
}
try{console.log(JSON.stringify(run(...process.argv.slice(2)),null,2))}
catch(e){console.error(e.message);process.exitCode=1}
