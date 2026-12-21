// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
// Approximate two-sided 95% Wald intervals with a common normal quantile.
// h is a confidence interval half-width. z cancels in the derived contrast.
export function contrast({rows,pair,correlation}){
 assert.ok(Array.isArray(pair)&&pair.length===2&&pair[0]!==pair[1])
 assert.ok(rows.length===new Set(rows.map(r=>r.id)).size)
 const [a,b]=pair.map(id=>rows.find(r=>r.id===id))
 assert.ok(a&&b&&a.time&&b.time&&a.time!==b.time,'Require two distinct visits')
 for(const k of ['population','comparison','endpoint','analysis','direction','metric']){
  assert.ok(a[k]&&a[k]===b[k],'Incompatible '+k)
 }
 assert.equal(a.metric,'difference','Additive differences only')
 assert.deepEqual([...a.cohorts].sort(),[...b.cohorts].sort())
 assert.ok(a.cohorts.length)
 assert.ok(correlation.length===2&&correlation.every(r=>Number.isFinite(r)&&Math.abs(r)<=1)&&correlation[0]<=correlation[1])
 function half(x){
  assert.ok(Number.isFinite(x.value)&&x.interval.length===2&&x.interval.every(Number.isFinite))
  const [l,h]=x.interval
  const w=(h-l)/2
  assert.ok(w>0&&Number.isFinite(w)&&l<x.value&&h>x.value&&Math.abs(l+w-x.value)<=.01*w,
    'Require nearly symmetric intervals on a difference scale')
  return w
 }
 const u=half(a),v=half(b),delta=b.value-a.value
 const at=rho=>{
   const h=Math.sqrt((u-v)**2+2*(1-rho)*u*v)
   assert.ok(Number.isFinite(delta)&&Number.isFinite(h))
   return {rho,interval:[delta-h,delta+h],includesZero:Math.abs(delta)<=h}
 }
 // A strict inequality is needed to exclude zero. The cutoff may be
 // outside [-1,1] when status cannot change over feasible correlations.
 const boundary=(u*u+v*v-delta*delta)/(2*u*v)
 assert.ok(Number.isFinite(boundary))
 return {pair,delta,excludesZeroAbove:boundary,widest:at(correlation[0]),narrowest:at(correlation[1]),
   grid:Array.from({length:101},(_,i)=>at(i===100?correlation[1]:correlation[0]+(correlation[1]-correlation[0])*i/100)),
   limit:'Approximation assuming symmetric 95% normal intervals with no adjustment. Correlation is between estimated effects. A fitted visit contrast requires the actual model covariance and a multiplicity plan.'}
}
