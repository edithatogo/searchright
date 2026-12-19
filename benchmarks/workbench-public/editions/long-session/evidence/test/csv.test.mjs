// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {parse,csv} from '../lib/csv.mjs'
test('rows, missing vs zero, escapes and Unicode survive input', () => {
  const parsed = parse('\ufeffid,note,x\r\n1,"text ""yes"", and\nα",\r\n2,3,0')
  assert.deepEqual(parsed.records,[{id:'1',note:'text "yes", and\nα',x:null},{id:'2',note:'3',x:'0'}])
  assert.deepEqual(parse(csv(parsed.header,parsed.records)),parsed)
})
test('invalid syntax and missing headers stop the import', () => {
  for (const x of ['',',a','id,id','a,b\nc','a\n"b','a\nb"c','a\n"b"c','a\nb\0']) assert.throws(()=>parse(x))
})
test('spreadsheet exports escape formula prefixes but retain negative numbers',()=>{
  assert.equal(csv(['a','b'],[{a:' =1+2',b:-1}]),'"a","b"\r\n"\' =1+2","-1"\r\n')
})
