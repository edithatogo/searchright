// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {rate,wilson,estimate} from '../lib/yield.mjs'
test('rates reproduce exact rational rounding and retain unknowns',()=>{
  assert.equal(rate(9,179467),5.01)
  assert.equal(rate(1,32,100),3.13)
  assert.equal(rate(0,12),0)
  assert.equal(rate(null,null),null)
  for(const args of [[2,1],[0,0],[0,null],[-1,1],[0.1,2],[10,11,-1]])assert.throws(()=>rate(...args))
})
test('limits include every observed fraction, including endpoints',()=>{
  assert.equal(wilson(0,20)[0],0)
  assert.equal(wilson(20,20)[1],100000)
  assert(Math.abs(wilson(5,10,1)[0]-0.23659309)<1e-7)
  for(let n=1;n<=100;n++)for(let k=0;k<=n;k++){
    const [l,h]=wilson(k,n,1)
    assert(l>=0&&l<=k/n&&h>=k/n&&h<=1)
  }
})
test('approximate counts cannot silently gain precise limits',()=>{
  const s={cases:34,denominator:650000,approx:true,precision:'approximate',scale:100000,positive:34,published:5.23}
  assert.deepEqual(estimate(s),{value:5.23,lower:null,upper:null})
  for(const change of [{positive:33},{published:5.22},{precision:'rounded'}])
    assert.throws(()=>estimate({...s,...change}))
})
