// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {number,n,count,pmid,day} from '../lib/types.mjs'
test('missing values stay missing and zero cases are valid',()=>{
  assert.equal(count(null),null)
  assert.equal(count('0'),0)
  assert.equal(number('-0.23'),-0.23)
  for(const bad of ['-1','1.5','9007199254740993','0',' 1','',undefined,'4%','1e10'])assert.throws(()=>n(bad))
})
test('strict publication alignment and real dates',()=>{
  assert.equal(day('2024-02-29'),'2024-02-29')
  for(const x of ['2023-02-29','2016','29/02/2024'])assert.throws(()=>day(x))
  assert.throws(()=>pmid('123456','https://pubmed.ncbi.nlm.nih.gov/123457/'))
})
