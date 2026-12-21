// SPDX-License-Identifier: Apache-2.0
// Reported rates are reproduced with half-up rounding using integer arithmetic.
export function rate(k,n,scale=100000) {
  if(!Number.isSafeInteger(scale)||scale<1)throw Error('Invalid scale')
  if(n!==null&&(!Number.isSafeInteger(n)||n<=0))throw Error('Invalid denominator')
  if(k!==null&&(!Number.isSafeInteger(k)||k<0||n===null||k>n))throw Error('Invalid numerator')
  if(k===null)return null
  const denominator=BigInt(n)
  const units=(200n*BigInt(scale)*BigInt(k)+denominator)/(2n*denominator)
  if(units>BigInt(Number.MAX_SAFE_INTEGER))throw Error('Rate out of range')
  return Number(units)/100
}

// Descriptive Wilson score limits for an observed binomial proportion.
// The limits do not model ascertainment, linkage, cluster sampling or coverage.
export function wilson(k,n,scale=100000){
  if(rate(k,n,scale)===null)return null
  const z=1.959963984540054
  const p=k/n, w=z*z/n
  const centre=(p+w/2)/(1+w)
  const half=z*Math.sqrt(p*(1-p)/n+w/(4*n))/(1+w)
  return [k===0?0:scale*(centre-half),k===n?scale:scale*(centre+half)]
}
export function estimate(s) {
  const value=rate(s.cases,s.denominator,s.scale)
  if (s.published!==null && s.published!==value)throw Error('Inconsistent rate '+s.id)
  if (s.positive!==null && (s.positive>s.denominator || (s.cases!==null&&s.positive<s.cases)))
    throw Error('Screening pathway out of order '+s.id)
  if(s.precision!==(value===null?'unknown':(s.approx?'approximate':'rounded')))
    throw Error('Precision conflict '+s.id)
  const interval=s.approx?null:wilson(s.cases,s.denominator,s.scale)
  return {value,lower:interval?.[0]??null,upper:interval?.[1]??null}
}
