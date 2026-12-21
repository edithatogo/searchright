// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {joint} from '../lib/joint.mjs'
import sample from '../examples/joint.json' with {type:'json'}

test('unknown overlap cannot combine fractured sites and patients',()=>{
  for(const patch of [{unit:'lesion'},{paired:64},{paired:76},{paired:null},{cohort:89},{marker:{n:90,yes:-1}}]){
    assert.throws(()=>joint({...sample,...patch}))
  }
  assert.deepEqual(joint(sample).ranges.markerOnly.counts,[25,40])
  assert.equal(joint({...sample,cohort:165,paired:0}).ranges.both.fractionOfPairs,null)
})
test('all binary assignments give the claimed endpoints for small overlapping samples',()=>{
  for(let n=1;n<=6;n++) for(let m=1;m<=6;m++) for(let k=0;k<=Math.min(m,n);k++){
    const bins=new Map()
    // Enumerate marker and symptom response vectors separately. First k people are paired.
    const ones=x=>x.toString(2).split('1').length-1,mask=(1<<k)-1
    for(let x=0;x<1<<n;x++) for(let y=0;y<1<<m;y++){
      const key=[ones(x),ones(y)].join()
      if(!bins.has(key)) bins.set(key,[])
      bins.get(key).push([x&y,x&~y,y&~x,~x&~y].map(v=>ones(mask&v)))
    }
    for(const [key,rows] of bins){
      const [a,b]=key.split(',').map(Number)
      const out=joint({cohort:n+m-k,paired:k,unit:'person',marker:{n,yes:a},symptom:{n:m,yes:b}})
      Object.entries(out.ranges).forEach(([field,val],i)=>{
        const col=rows.map(r=>r[i])
        assert.deepEqual(val.counts,[Math.min(...col),Math.max(...col)])
        assert.deepEqual(val.witnessIndices.map(index=>out.tables[index][field]),val.counts)
      })
    }
  }
})
