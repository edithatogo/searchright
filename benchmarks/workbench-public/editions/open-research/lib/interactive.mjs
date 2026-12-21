// SPDX-License-Identifier: Apache-2.0
import {createHash} from 'node:crypto'
import {writeFileSync,readFileSync} from 'node:fs'
import {createReview} from '../web/controller.mjs'
import {mount} from '../web/session.mjs'
import {sha,requireThat} from './core.mjs'
import {trainingPack} from './workspace.mjs'
import {responseTemplate} from './benchmark.mjs'

function resource(path){
 return readFileSync(new URL('../web/'+path,import.meta.url),'utf8').replace(/\r\n?/g,'\n')
}
function pack(x){
 return JSON.stringify(x).replaceAll('<','\\u003c').replaceAll('>','\\u003e')
 .replaceAll('&','\\u0026').replaceAll('\u2028','\\u2028').replaceAll('\u2029','\\u2029')
}
export function exercise(model=trainingPack().model){
 const {packet}=model
 responseTemplate(packet)
 const body="'use strict';\n"+createReview.toString()+'\n'+mount.toString()+'\nmount('+pack(packet)+',createReview);\n'
 const script=body.replace(/\r\n?/g,'\n')
 requireThat(!/<\/script/i.test(script),'Unsafe closing tag')
 const digest=createHash('sha256').update(script).digest('base64')
 return resource('exercise.html').replace('__HASH__',()=>digest)
   .replace('__CSS__',()=>resource('exercise.css')).replace('__SCRIPT__',()=>script)
}
export function saveExercise(path){
 const html=exercise()
 writeFileSync(path,html,{flag:'wx',mode:0o600})
 requireThat(readFileSync(path,'utf8')===html,'Export failed')
 return {bytes:Buffer.byteLength(html),sha256:sha(html)}
}
