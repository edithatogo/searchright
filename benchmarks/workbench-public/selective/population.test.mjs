// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {latest} from './check.mjs'
import {components} from './study.mjs'
import {assess} from '../local/assess.mjs'
import {readFileSync} from 'node:fs'
test('component coverage cannot be substituted for a composite risk set',()=>{
  const {check,observations}=latest()
  assert.equal(check.components.classified,4393)
  assert.deepEqual(check.components.protocol,{pci:1901,cabg:1842,total:3743})
  assert.deepEqual(check.components.universal,{pci:1286,cabg:1278,total:2564})
  assert.equal(check.components.compositeDenominator,null)
  const x=observations.bergmark
  assert.throws(()=>components({...x,unknown:0},4394))
  assert.throws(()=>components({...x,universal:[726,474,814,804]},4394))
})
test('original brief was eligible, recorded history closes it',()=>{
  const {check:{challenge}}=latest()
  const first=JSON.parse(readFileSync(new URL('./input.json',import.meta.url)))
  first.review=challenge.review
  assert.equal(assess(first).route,'candidate')
  first.history=[challenge.history]
  assert.equal(assess(first).route,'hold')
})
