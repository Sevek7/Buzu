/** Intersect the rendered cubic head contour with the band's attachment height.
 * Using the live outline also follows its asymmetric yaw and flame deformation. */
export function flameNinjaAttachment(outline:string,y=286){
  const values=outline.match(/-?\d+(?:\.\d+)?/g)?.map(Number)??[];
  let startX=values[0]??400,startY=values[1]??y,left=Infinity;
  const cubic=(a:number,b:number,c:number,d:number,t:number)=>{const u=1-t;return u*u*u*a+3*u*u*t*b+3*u*t*t*c+t*t*t*d;};
  for(let i=2;i+5<values.length;i+=6){
    const [bx,by,cx,cy,dx,dy]=values.slice(i,i+6) as [number,number,number,number,number,number];
    if(y>=Math.min(startY,by,cy,dy)&&y<=Math.max(startY,by,cy,dy)){
      // Subdivision brackets crossings even where a cubic doubles back.
      for(let step=0;step<8;step++){
        let lo=step/8,hi=(step+1)/8,lowY=cubic(startY,by,cy,dy,lo)-y;
        const highY=cubic(startY,by,cy,dy,hi)-y;
        if(lowY*highY>0)continue;
        for(let iteration=0;iteration<18;iteration++){
          const mid=(lo+hi)/2,midY=cubic(startY,by,cy,dy,mid)-y;
          if(lowY*midY<=0)hi=mid;else{lo=mid;lowY=midY;}
        }
        left=Math.min(left,cubic(startX,bx,cx,dx,(lo+hi)/2));
      }
    }
    startX=dx;startY=dy;
  }
  // The knot is painted behind the skull. Its 18-unit radius overlaps the
  // band by 13 units, so neither yaw nor flutter can open a background seam.
  return {x:Number.isFinite(left)?left-5:183,y};
}
