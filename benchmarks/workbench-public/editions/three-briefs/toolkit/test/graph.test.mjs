// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {records,loadFiles} from '../lib/data.mjs'
import {graph,baseLinks} from '../lib/graph.mjs'
const files=loadFiles(),rows=records(files)
test('includes pooled evidence but keeps topical links independent',()=>{
  const {buckets}=graph(rows,baseLinks)
  const get=id=>buckets.find(x=>x.ids.includes(id))
  assert.equal(get('prior/M2.1'),get('prior/M2.2'))
  assert.equal(get('prior/M2.1').ids.length,3)
  assert.notEqual(get('prior/M2.1'),get('prior/A2.3'))
  assert.equal(get('legacy/sma:1'),get('legacy/sma:3'))
  assert.ok(buckets.every(x=>x.seenBefore&&!x.hasCurrent))
  assert.throws(()=>graph(rows,[['prior/M2.1','typo','relation']]),/Unknown/)
  assert.throws(()=>graph(rows,[['prior/M2.1','prior/A2.3','relation','unknown']]),/Invalid/)
})
test('a duplicate edition yields zero truly new source groups',()=>{
  const all=records(files,files.reviewed)
  const a=graph(all,baseLinks),b=graph(all.reverse(),baseLinks)
  assert.equal(a.buckets.filter(x=>x.hasCurrent&&!x.seenBefore).length,0)
  const pack=x=>x.buckets.map(v=>JSON.stringify(v)).sort()
  assert.deepEqual(pack(a),pack(b))
})
