// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {attrition,compare,equalMeans} from './lib/threshold.mjs'
import {joint} from './lib/joint.mjs'
import {selection} from './lib/selection.mjs'

import {reuse} from './lib/reuse.mjs'
import {history} from './lib/history.mjs'
import {align} from './lib/align.mjs'
import {contrast} from './lib/contrast.mjs'
const [command,file,...args]=process.argv.slice(2)
const tools=new Map([['contrast',contrast],['align',align],['history',history],['reuse',reuse],['score',attrition],['compare',compare],['equal',equalMeans],['joint',joint],['selection',selection]])
if(!tools.has(command)||!file||args.length){
 console.error('Usage: node explore.mjs score|compare|equal|joint|selection|reuse|history|align|contrast file.json')
 process.exitCode=2
}else{
 try{
   const x=JSON.parse(readFileSync(file,'utf8'))
   console.log(JSON.stringify({command,label:x.label,result:tools.get(command)(x)},null,2))
 }catch(e){console.error(e.message);process.exitCode=1}
}
