import {describe,expect,it} from 'vitest';
import source from '../flame/FlameRenderer.vue?raw';
import casualSource from '../flame/FlameCasualArt.vue?raw';
import sportsSource from '../flame/FlameSportsArt.vue?raw';
import chefSource from '../flame/FlameChefArt.vue?raw';
import magicianSource from '../flame/FlameMagicianArt.vue?raw';
import detectiveSource from '../flame/FlameDetectiveArt.vue?raw';
import scholarSource from '../flame/FlameScholarArt.vue?raw';
import ninjaSource from '../flame/FlameNinjaArt.vue?raw';
import winterSource from '../flame/FlameWinterArt.vue?raw';
import explorerSource from '../flame/FlameExplorerArt.vue?raw';
import businessSource from '../flame/FlameBusinessArt.vue?raw';
import {FlameRig} from '../flame/FlameRig';
import {flameExpressions,projectFace,flameHeadGeometry,flameTearPose} from '../flame/flameDesign';
import {configureFlameTracking,flameGazeAt} from '../flame/flameTracking';
import {makeRestState} from '../character/BuzuConfig';
import {AnimationController} from '../animation/AnimationController';
import {IdleAnimations} from '../animation/idleAnimations';
import {flameTrackingVolume} from '../flame/flamePerspective';
import {flameNinjaAttachment} from '../flame/flameNinjaAttachment';

function fixture(){
  const names=[...(source+casualSource+sportsSource+chefSource+magicianSource+detectiveSource+scholarSource+ninjaSource+winterSource+explorerSource+businessSource).matchAll(/data-flame-part="([a-zA-Z0-9]+)"/g)].map(m=>m[1]!);
  for(const side of ['Left','Right'])for(const part of ['winterSleeveBase','winterSleeve','winterSleeveShine','winterForearm','winterForearmShine','winterCuff','winterPants','winterBoot'])names.push(part+side);
  for(const side of ['Left','Right'])for(const part of ['ninjaPants','ninjaBoot','ninjaSleeveBase','ninjaSleeve','ninjaForearm','ninjaForearmShine','ninjaShoulder','ninjaCuff'])names.push(part+side);
  for(const side of ['Left','Right'])for(const part of ['scholarSleeveBase','scholarSleeve','scholarBook','scholarBookOutside','scholarBookInside','scholarPants','scholarForearm','scholarCuff'])names.push(part+side);
  for(const side of ['Left','Right'])for(const part of ['detectivePants','detectiveShoe','detectiveSleeveBase','detectiveSleeve','detectiveForearm','detectiveCuff','detectiveMagnifier'])names.push(part+side);
  for(const side of ['Left','Right'])for(const part of ['casualSleeve','casualSleeveBase','sportsSleeve','sportsSleeveBase','sportsShorts','chefSleeve','chefSleeveBase','chefPants','chefUtensil','magicianSleeve','magicianSleeveBase','magicianPants','magicianBoot','magicianStaff'])names.push(part+side);
  for(const side of ['Left','Right'])for(const part of ['explorerSleeveBase','explorerSleeve','explorerShorts','explorerShoe'])names.push(part+side);
  for(const side of ['Left','Right'])for(const part of ['businessSleeveBase','businessSleeve','businessForearm','businessCuff','businessPants','businessShoe','businessCase'])names.push(part+side);
  names.push('magicianCapeBehind','magicianCapeRear','explorerPackBehind','explorerPackRear');
  for(const side of ['Left','Right'])for(const part of ['armBase','armBaseShape','arm','armFront','armShape','armShine','forearmShape','forearmShine','hand','handShape','handCrease','handShine','joints','jointLine','elbowJoint','wristJoint','eye','eyeClip','eyeNormal','pupil','eyeClosed','eyeHeart','brow','tear'])names.push(part+side);
  const nodes=new Map(names.map(name=>[name,{dataset:{flamePart:name},values:new Map<string,string>(),setAttribute(key:string,value:string){this.values.set(key,value);}}]));
  const attributes=new Map<string,string>(),svg={querySelectorAll:()=>[...nodes.values()],setAttribute:(key:string,value:string)=>{attributes.set(key,value);}};
  return {rig:new FlameRig(svg as unknown as SVGSVGElement),nodes,attributes,value:(part:string,key:string)=>nodes.get(part)!.values.get(key)};
}
describe('flame character projection and existing-clock adapter',()=>{
  it('completes visual transitions on time when explicitly rendering at 15 FPS',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('happy',false,1);
    for(let i=1;i<=15;i++){s.fxPhase=i/15;rig.render(s,.1);}
    expect(value('eyeNormalLeft','opacity')).toBe('0');expect(value('eyeClosedLeft','opacity')).toBe('1');
  });
  it('shares one identical head contour while preserving every paint/clip attachment',()=>{
    expect(source).toContain('id="f-head-contour" data-flame-part="headContour"');
    for(const part of ['headClip','faceHandClip','headShape','headRim','heat','flameAura','coolTint']){
      expect(source).toMatch(new RegExp(`<use(?=[^>]*data-flame-part="${part}")(?=[^>]*href="#f-head-contour")[^>]*>`));
    }
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);expect(value('headContour','d')).toBe(flameHeadGeometry().outline);
  });
  it('paints expression motifs and particles above headwear and keeps their head attachment',()=>{
    const effects=source.indexOf('data-flame-part="headEffects"');
    expect(effects).toBeGreaterThan(source.indexOf('data-flame-part="headAccessories"'));
    expect(effects).toBeGreaterThan(source.indexOf('data-flame-part="faceHandOverlay"'));
    for(const part of ['motifs','sleep','excitement'])expect(source.indexOf(`data-flame-part="${part}"`)).toBeGreaterThan(effects);
    expect(source.indexOf('<FlamePerformanceArt region="head"/>')).toBeGreaterThan(effects);
    expect(source.indexOf('<FlamePerformanceArt region="body"/>')).toBeGreaterThan(source.indexOf('data-flame-part="headAccessories"'));
    const {rig,value}=fixture(),s=makeRestState();
    for(const outfit of ['bare','winter','chef','magician','detective','casual','ninja','scholar','explorer','business'] as const){
      rig.setOutfit(outfit);
      for(const yaw of [-25,0,25]){s.headYaw=yaw;s.headPitch=-10;s.headAngle=7;s.fxPhase+=.03;rig.render(s);expect(value('headEffects','transform')).toBe(value('head','transform'));}
      rig.setBodyVisible(false);expect(value('headEffects','transform')).toBe(value('head','transform'));rig.setBodyVisible(true);
    }
  });
  it('fits Business sleeves and trousers to the native rig and restores exposed skin on removal',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('business');
    expect(value('businessTorso','opacity')).toBe('1');expect(value('torsoSkin','display')).toBe('none');expect(value('headSurface','clip-path')).toBe('none');
    for(const expression of ['neutral','excited','thinking','love','whistle'] as const){rig.setExpression(expression,true);
      for(const side of ['Left','Right']){expect(value(`businessSleeveBase${side}`,'d')).toBe(value(`armBaseShape${side}`,'d'));expect(value(`businessSleeve${side}`,'d')).toBe(value(`armShape${side}`,'d'));expect(value(`businessForearm${side}`,'d')).toBe(value(`forearmShape${side}`,'d'));expect(value(`businessCuff${side}`,'opacity')).toBe('1');expect(value(`legSkin${side}`,'display')).toBe('none');expect(value(`footSkin${side}`,'display')).toBe('none');expect(value(`handShape${side}`,'fill')).toBe('url(#f-limb)');}
    }
    rig.setOutfit('bare');for(const part of ['businessTorso','businessSleeveLeft','businessForearmRight','businessCuffLeft','businessPantsRight','businessShoeLeft','businessCaseRight'])expect(value(part,'opacity')).toBe('0');expect(value('torsoSkin','display')).toBe('inline');expect(value('legSkinRight','display')).toBe('inline');expect(value('footSkinLeft','display')).toBe('inline');
  });
  it('carries the Business briefcase at the hand, yields to acting/manual joints and reverses in Back',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('business');
    expect(value('businessCaseRight','opacity')).toBe('1');expect(value('businessCaseLeft','opacity')).toBe('0');expect(value('businessCaseRight','transform')).not.toContain('NaN');
    rig.setExpression('thinking',true);expect(value('businessCaseRight','opacity')).toBe('0');rig.setExpression('neutral',true);
    rig.setArmJoints('Right',{shoulder:50,elbow:-90,wrist:5},true);expect(value('businessCaseRight','opacity')).toBe('0');expect(value('businessForearmRight','d')).toBe(value('forearmShapeRight','d'));rig.setArmJoints('Right',null,true);
    rig.setView(180,true);expect(value('businessCaseLeft','opacity')).toBe('1');expect(value('businessCaseRight','opacity')).toBe('0');expect(value('businessFrontDetails','opacity')).toBe('0');expect(value('businessBackDetails','opacity')).toBe('1');
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');
  });
  it('attaches Explorer clothes to native arms, legs and feet and restores other outfits',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('explorer');
    expect(value('explorerTorso','opacity')).toBe('1');expect(value('explorerHeadwear','opacity')).toBe('1');expect(value('torsoSkin','display')).toBe('inline');expect(value('headSurface','clip-path')).toBe('none');
    for(const expression of ['neutral','excited','thinking','love','sleepy'] as const){rig.setExpression(expression,true);
      for(const side of ['Left','Right']){expect(value(`explorerSleeve${side}`,'transform')).toBe(value(`casualSleeve${side}`,'transform'));expect(value(`explorerShorts${side}`,'opacity')).toBe('1');expect(value(`explorerShoe${side}`,'opacity')).toBe('1');expect(value(`legSkin${side}`,'display')).toBe('inline');expect(value(`footSkin${side}`,'display')).toBe('none');expect(value(`handShape${side}`,'fill')).toBe('url(#f-limb)');}
    }
    rig.setOutfit('bare');for(const part of ['explorerTorso','explorerHeadwear','explorerPackBehind','explorerPackRear','explorerSleeveLeft','explorerShortsRight','explorerShoeLeft'])expect(value(part,'opacity')).toBe('0');expect(value('footSkinLeft','display')).toBe('inline');
  });
  it('keeps Explorer goggles attached in head-only mode and the backpack behind the body from Front',()=>{
    const {rig,value,attributes}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('explorer');
    expect(value('explorerPackRear','opacity')).toBe('0');expect(value('explorerGoggles','opacity')).toBe('1');
    for(const yaw of [-25,25]){s.headYaw=yaw;rig.render(s);expect(value('headAccessories','transform')).toBe(value('head','transform'));expect(value('explorerGoggles','transform')).not.toContain('NaN');}
    s.headYaw=0;rig.setView(180,true);expect(value('explorerGoggles','opacity')).toBe('0');expect(value('explorerBandBack','opacity')).toBe('1');expect(value('explorerPackRear','opacity')).toBe('1');expect(value('explorerFrontDetails','opacity')).toBe('0');
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('explorerHeadwear','opacity')).toBe('1');expect(attributes.get('viewBox')).toBe('140 20 520 570');
  });
  it('fits the Winter puffer sleeves, cuffs and boots without changing facial acting or hand articulation',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('excited',true);
    const mouth=value('mouthShape','d'),hand=value('handRight','transform');rig.setOutfit('winter');
    expect(value('mouthShape','d')).toBe(mouth);expect(value('handRight','transform')).toBe(hand);expect(value('mouth','opacity')).toBe('1');
    expect(value('winterTorso','opacity')).toBe('1');expect(value('winterScarf','opacity')).toBe('1');expect(value('winterHat','opacity')).toBe('1');expect(value('torsoSkin','display')).toBe('none');
    for(const expression of ['neutral','happy','thinking','love','sleepy'] as const){
      rig.setExpression(expression,true);
      for(const side of ['Left','Right']){
        expect(value(`winterSleeveBase${side}`,'d')).toBe(value(`armBaseShape${side}`,'d'));expect(value(`winterSleeve${side}`,'d')).toBe(value(`armShape${side}`,'d'));expect(value(`winterForearm${side}`,'d')).toBe(value(`forearmShape${side}`,'d'));
        expect(value(`winterCuff${side}`,'opacity')).toBe('1');expect(value(`winterBoot${side}`,'opacity')).toBe('1');expect(value(`legSkin${side}`,'display')).toBe('none');expect(value(`footSkin${side}`,'display')).toBe('none');expect(value(`handShape${side}`,'fill')).toBe('url(#f-limb)');
      }
    }
    rig.setArmJoints('Left',{shoulder:67,elbow:-85,wrist:10},true);expect(value('winterSleeveLeft','d')).toBe(value('armShapeLeft','d'));
    rig.setOutfit('bare');for(const part of ['winterTorso','winterScarf','winterHat','winterEarWarmers','winterForearmRight','winterCuffLeft','winterBootLeft','winterPantsRight'])expect(value(part,'opacity')).toBe('0');
    expect(value('torsoSkin','display')).toBe('inline');expect(value('legSkinLeft','display')).toBe('inline');expect(value('footSkinRight','display')).toBe('inline');expect(value('headSurface','clip-path')).toBe('none');
  });
  it('keeps the Winter hat attached and the scarf clock frozen, with distinct front/back and head-only framing',()=>{
    const {rig,value,attributes}=fixture(),s=makeRestState();rig.render(s);rig.setOutfit('winter');
    expect(value('headSurface','clip-path')).toBe('url(#f-winter-head-cut)');expect(value('winterHatLabel','opacity')).toBe('1');expect(value('winterScarfFront','opacity')).toBe('1');
    s.fxPhase=1.5;s.headYaw=-18;s.headPitch=-10;rig.render(s);const tail=value('winterScarfTail','transform');rig.render(s);expect(value('winterScarfTail','transform')).toBe(tail);expect(value('headAccessories','transform')).toBe(value('head','transform'));
    s.reducedMotion=true;s.headYaw=0;rig.setView(180,true);expect(value('winterFrontDetails','opacity')).toBe('0');expect(value('winterBackDetails','opacity')).toBe('1');expect(value('winterScarfFront','opacity')).toBe('0');expect(value('winterHatLabel','opacity')).toBe('0');expect(value('winterHatBack','opacity')).toBe('1');
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');expect(value('winterHat','opacity')).toBe('1');expect(attributes.get('viewBox')).toBe('110 0 580 590');
    rig.setOutfit('ninja');expect(value('winterHat','opacity')).toBe('0');expect(value('headSurface','clip-path')).toBe('none');expect(value('ninjaHeadwear','opacity')).toBe('1');
  });
  it('shows only the book backs in Front, conceals the holding palm and restores it for gestures and other outfits',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('scholar');
    for(const yaw of [-35,0,35]){
      s.headYaw=yaw;rig.render(s);
      for(const side of ['Left','Right']){expect(value(`scholarBookOutside${side}`,'opacity')).toBe('1');expect(value(`scholarBookInside${side}`,'opacity')).toBe('0');}
      expect(value('scholarBookRight','opacity')).toBe('1');expect(value('handShapeRight','opacity')).toBe('0');expect(value('handCreaseRight','opacity')).toBe('0');expect(value('handShineRight','opacity')).toBe('0');expect(value('scholarCuffRight','opacity')).toBe('0');
      expect(value('handShapeLeft','opacity')).toBe('1');
    }
    rig.setExpression('thinking',true);expect(value('scholarBookRight','opacity')).toBe('0');expect(value('handShapeRight','opacity')).toBe('1');expect(value('scholarCuffRight','opacity')).toBe('1');
    rig.setExpression('neutral',true);rig.setView(180,true);
    for(const side of ['Left','Right']){expect(value(`scholarBookOutside${side}`,'opacity')).toBe('0');expect(value(`scholarBookInside${side}`,'opacity')).toBe('1');}
    expect(value('handShapeLeft','opacity')).toBe('0');expect(value('handShapeRight','opacity')).toBe('1');
    rig.setOutfit('bare');for(const side of ['Left','Right']){expect(value(`handShape${side}`,'opacity')).toBe('1');expect(value(`handCrease${side}`,'opacity')).toBe('1');expect(value(`handShine${side}`,'opacity')).toBe('0.5');}
  });
  it('anchors the Ninja knot to the live band edge through left/right tracking and flame motion',()=>{
    const rectangle='M200 200 C333 200 467 200 600 200 C600 233 600 333 600 400 C467 400 333 400 200 400 C200 333 200 233 200 200Z';
    expect(flameNinjaAttachment(rectangle).x).toBeCloseTo(195,3);
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setOutfit('ninja');
    for(const yaw of [-35,-25,-18,-9,0,9,18,25,35])for(const phase of [0,.8,2.2,4]){
      s.headYaw=yaw;s.fxPhase=phase;rig.render(s);
      const anchor=flameNinjaAttachment(value('headContour','d')!),coords=value('ninjaHeadTies','transform')!.match(/translate\(([-.\d]+) ([-.\d]+)\)/)!;
      expect(Number(coords[1])).toBeCloseTo(anchor.x,1);expect(Number(coords[2])).toBe(286);
      const bandEdge=anchor.x+5;
      expect(Number(coords[1])+18-bandEdge).toBeGreaterThan(12.9);
      expect(value('headAccessories','transform')).toBe(value('head','transform'));
    }
    const knot=value('ninjaHeadTies','transform');rig.render(s);expect(value('ninjaHeadTies','transform')).toBe(knot);
  });
  it('fits the Ninja suit and gloves to solved limbs without changing eye acting or exposed skin in other outfits',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('excited',true);
    const eye=value('eyeClipRight','d'),hand=value('handRight','transform');rig.setOutfit('ninja');
    expect(value('eyeClipRight','d')).toBe(eye);expect(value('handRight','transform')).toBe(hand);
    expect(value('mouth','opacity')).toBe('0');expect(value('torsoSkin','display')).toBe('none');expect(value('headSurface','clip-path')).toBe('none');
    for(const side of ['Left','Right']){
      expect(value(`legSkin${side}`,'display')).toBe('none');expect(value(`footSkin${side}`,'display')).toBe('none');
      expect(value(`ninjaSleeveBase${side}`,'d')).toBe(value(`armBaseShape${side}`,'d'));expect(value(`ninjaSleeve${side}`,'d')).toBe(value(`armShape${side}`,'d'));
      expect(value(`ninjaForearm${side}`,'d')).toBe(value(`forearmShape${side}`,'d'));expect(value(`handShape${side}`,'fill')).toBe('url(#f-ninja-cloth)');
      expect(value(`ninjaPants${side}`,'opacity')).toBe('1');expect(value(`ninjaBoot${side}`,'opacity')).toBe('1');
    }
    rig.setArmJoints('Right',{shoulder:67,elbow:-85,wrist:10},true);expect(value('ninjaShoulderRight','transform')).toBe('translate(-12 4) rotate(67)');
    rig.setOutfit('bare');for(const part of ['ninjaTorso','ninjaCollar','ninjaScarf','ninjaHeadwear','ninjaSleeveLeft','ninjaForearmRight','ninjaCuffRight','ninjaBootLeft'])expect(value(part,'opacity')).toBe('0');
    expect(value('mouth','opacity')).toBe('1');expect(value('torsoSkin','display')).toBe('inline');expect(value('legSkinLeft','display')).toBe('inline');expect(value('footSkinRight','display')).toBe('inline');
    expect(value('handShapeRight','fill')).toBe('url(#f-limb)');expect(value('handShapeRight','stroke')).toBe('#edbfda');expect(value('handShineRight','opacity')).toBe('0.5');
  });
  it('keeps the Ninja mask attached under tracking, turns the band and belt, and retains headwear in head-only mode',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('ninja');
    for(const yaw of [-18,0,18])for(const pitch of [-12,0,12]){s.headYaw=yaw;s.headPitch=pitch;rig.render(s);expect(value('ninjaMaskSurface','transform')).toBe(value('face','transform'));expect(value('mouth','opacity')).toBe('0');}
    s.headYaw=0;s.headPitch=0;rig.render(s);expect(value('ninjaHeadPlate','opacity')).toBe('1');expect(value('ninjaBeltFront','opacity')).toBe('1');
    expect(value('ninjaMaskTop','d')).toBe(value('ninjaMaskShape','d')!.replace(' V660 H100Z',''));
    expect(value('ninjaMaskTop','d')).toContain('Q420 435 427 438'); // A soft nose peak rises above the cheek edge.
    rig.setView(180,true);expect(value('ninjaHeadPlate','opacity')).toBe('0');expect(value('ninjaKnotRear','opacity')).toBe('1');expect(value('ninjaBeltFront','opacity')).toBe('0');expect(value('ninjaBeltBack','opacity')).toBe('1');
    expect(value('ninjaMaskTop','d')).not.toContain(' 435 '); // Rear cloth has no nose-shaped protrusion.
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');expect(value('ninjaHeadwear','opacity')).toBe('1');
    const mask=value('ninjaMaskShape','d');rig.render(s);expect(value('ninjaMaskShape','d')).toBe(mask);
    rig.setOutfit('scholar');expect(value('ninjaHeadwear','opacity')).toBe('0');expect(value('scholarGlasses','opacity')).toBe('0');rig.setBodyVisible(true);expect(value('footSkinLeft','display')).toBe('inline');
  });
  it('fits Scholar trousers below the belt, follows the existing legs and restores uncovered skin on outfit changes',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('scholar');
    for(const part of ['torsoSkin','torsoSkinShine']){expect(value(part,'display')).toBe('none');expect(value(part,'clip-path')).toBe('none');}
    for(const side of ['Left','Right']){expect(value(`scholarPants${side}`,'opacity')).toBe('1');expect(value(`legSkin${side}`,'display')).toBe('none');expect(value(`footSkin${side}`,'display')).toBe('inline');}
    expect(value('scholarWaist','opacity')).toBe('1');expect(value('scholarWaistFront','opacity')).toBe('1');expect(value('scholarWaistBack','opacity')).toBe('0');
    s.footLeftX=16;s.footRightY=-12;rig.render(s);expect(value('legLeft','transform')).toContain('translate(32 0)');expect(value('legRight','transform')).toContain('translate(0 -28.8)');
    rig.setView(180,true);expect(value('scholarWaistFront','opacity')).toBe('0');expect(value('scholarWaistBack','opacity')).toBe('1');
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');
    for(const outfit of ['bare','cape','casual','sports','chef','magician','detective'] as const){
      rig.setOutfit(outfit);rig.setBodyVisible(true);expect(value('scholarWaist','opacity')).toBe('0');expect(value('scholarPantsRight','opacity')).toBe('0');expect(value('torsoSkin','clip-path')).toBe('none');rig.setBodyVisible(false);
    }
    rig.setOutfit('bare');rig.setBodyVisible(true);expect(value('legSkinLeft','display')).toBe('inline');expect(value('footSkinRight','display')).toBe('inline');
  });
  it('keeps Scholar rims aligned with both eyes through yaw, pitch, blink and expressions',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('scholar');
    const before=value('mouthShape','d');
    for(const yaw of [-18,0,18])for(const pitch of [-12,0,12])for(const blink of [0,.5,1]){
      s.headYaw=yaw;s.headPitch=pitch;s.eyeOpen=blink;rig.render(s);
      expect(value('scholarGlassesFace','transform')).toBe(value('face','transform'));
      expect(value('scholarTempleSurface','transform')).toBe(value('face','transform'));
      expect(value('scholarGlasses','transform')).toBeUndefined(); // Head-space clip must not move with facial pitch.
      if(yaw>0){expect(Number(value('scholarTempleRight','opacity'))).toBeLessThan(.1);expect(value('scholarTempleLeft','opacity')).toBe('1');}
      else if(yaw<0){expect(Number(value('scholarTempleLeft','opacity'))).toBeLessThan(.1);expect(value('scholarTempleRight','opacity')).toBe('1');}
      else for(const side of ['Left','Right'])expect(value(`scholarTemple${side}`,'opacity')).toBe('1');
      for(const side of ['Left','Right'])expect(value(`scholarRim${side}`,'transform')).toBe(value(`eye${side}`,'transform'));
      expect(value('scholarGlasses','opacity')).toBe('1');
    }
    expect(value('mouthShape','d')).toBe(before);expect(value('headSurface','clip-path')).toBe('none');expect(value('torsoSkin','display')).toBe('none');
    s.headYaw=0;rig.setView(180,true);expect(value('scholarGlasses','opacity')).toBe('0');
    expect(value('scholarShirt','opacity')).toBe('1');expect(value('scholarShirtFront','opacity')).toBe('0');expect(value('scholarShirtBack','opacity')).toBe('1');
  });
  it('attaches the Scholar book and sleeves to the existing hands and joints and clears the outfit completely',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('scholar');
    expect(value('scholarBookRight','opacity')).toBe('1');expect(value('scholarBookLeft','opacity')).toBe('0');
    s.armRightAngle=40;rig.render(s);const carryingAngle=Number(value('armFrontRight','transform')!.match(/rotate\(([-.\d]+)/)![1]);
    expect(Math.abs(carryingAngle)).toBeLessThan(15);expect(Math.abs(carryingAngle)).toBeGreaterThan(0);s.armRightAngle=0;rig.render(s);
    const book=value('scholarBookRight','transform');rig.render(s);expect(value('scholarBookRight','transform')).toBe(book);
    rig.setExpression('love',true);expect(value('scholarBookRight','opacity')).toBe('0');
    rig.setArmJoints('Left',{shoulder:67,elbow:-85,wrist:10},true);
    expect(value('scholarSleeveLeft','d')).toBe(value('armShapeLeft','d'));expect(value('scholarSleeveBaseLeft','d')).toBe(value('armBaseShapeLeft','d'));expect(value('scholarForearmLeft','d')).toBe(value('forearmShapeLeft','d'));
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');expect(value('scholarGlasses','opacity')).toBe('1');
    rig.setOutfit('detective');rig.setBodyVisible(true);for(const part of ['scholarGlasses','scholarShirt','scholarBookRight','scholarSleeveLeft','scholarForearmRight','scholarCuffLeft'])expect(value(part,'opacity')).toBe('0');
    expect(value('detectiveHat','opacity')).toBe('1');expect(value('detectiveTorso','opacity')).toBe('1');
  });
  it('fits Detective sleeves to both solved links and retains manual joints and facial acting',()=>{
    const {rig,value,attributes}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);
    const mouth=value('mouthShape','d');rig.setOutfit('detective');
    expect(value('mouthShape','d')).toBe(mouth);
    expect(value('torsoSkin','display')).toBe('none');expect(value('legSkinLeft','display')).toBe('none');
    expect(value('headSurface','clip-path')).toBe('url(#f-detective-head-cut)');
    expect(value('detectiveMagnifierRight','opacity')).toBe('1');expect(value('detectiveMagnifierLeft','opacity')).toBe('0');
    for(const expression of ['neutral','excited','thinking','love','sleepy'] as const){
      rig.setExpression(expression,true);
      for(const side of ['Left','Right']){
        expect(value(`detectiveSleeve${side}`,'d')).toBe(value(`armShape${side}`,'d'));
        expect(value(`detectiveSleeveBase${side}`,'d')).toBe(value(`armBaseShape${side}`,'d'));
        expect(value(`detectiveForearm${side}`,'d')).toBe(value(`forearmShape${side}`,'d'));
      }
    }
    expect(value('detectiveMagnifierRight','opacity')).toBe('0');
    rig.setArmJoints('Right',{shoulder:67,elbow:-85,wrist:10},true);const hand=value('handRight','transform');
    rig.setOutfit('bare');expect(value('handRight','transform')).toBe(hand);
    for(const part of ['detectiveTorso','detectiveHat','detectiveCuffRight','detectiveForearmLeft','detectiveShoeRight','detectivePantsLeft','detectiveMagnifierRight'])expect(value(part,'opacity')).toBe('0');
    expect(value('torsoSkin','display')).toBe('inline');expect(value('footSkinRight','display')).toBe('inline');
    expect(value('headSurface','clip-path')).toBe('none');expect(attributes.get('data-outfit')).toBe('bare');
  });
  it('turns the Detective details, freezes its resting gesture and retains the cap in head-only mode',()=>{
    const {rig,value,attributes}=fixture(),s=makeRestState();rig.render(s);rig.setOutfit('detective');
    for(let i=1;i<=80;i++){s.fxPhase=i*.05;rig.render(s);}
    const hand=value('handRight','transform'),lens=value('detectiveMagnifierRight','transform');
    rig.render(s);expect(value('handRight','transform')).toBe(hand);expect(value('detectiveMagnifierRight','transform')).toBe(lens);
    s.reducedMotion=true;rig.render(s);rig.setView(180,true);
    expect(value('detectiveFrontDetails','opacity')).toBe('0');expect(value('detectiveBackDetails','opacity')).toBe('1');
    expect(value('detectiveCoatBase','opacity')).toBe('0');
    expect(value('detectiveHatBack','opacity')).toBe('1');expect(value('detectiveMagnifierLeft','opacity')).toBe('1');
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');
    expect(value('detectiveHat','opacity')).toBe('1');expect(attributes.get('viewBox')).toBe('140 15 520 575');
    rig.setOutfit('magician');expect(value('detectiveHat','opacity')).toBe('0');expect(value('headSurface','clip-path')).toBe('url(#f-mage-head-cut)');
  });
  it('turns the Magician cape and staff with Buzu and restores exposed skin on outfit changes',()=>{
    const {rig,value}=fixture(),s=makeRestState();
    s.reducedMotion=true;rig.render(s);rig.setOutfit('magician');
    expect(value('headSurface','clip-path')).toBe('url(#f-mage-head-cut)');
    expect(value('magicianHeadCut','transform')).toBe(value('magicianHatTilt','transform'));
    expect(value('magicianStaffRight','opacity')).toBe('1');
    expect(value('magicianCapeRear','opacity')).toBe('0');
    expect(value('legSkinRight','display')).toBe('none');
    expect(value('footSkinLeft','display')).toBe('none');
    rig.setView(180,true);
    expect(value('magicianCapeRear','opacity')).toBe('1');
    expect(value('magicianStaffLeft','opacity')).toBe('1');
    expect(value('magicianStaffRight','opacity')).toBe('0');
    rig.setBodyVisible(false);
    expect(value('body','display')).toBe('none');
    expect(value('magicianHat','opacity')).toBe('1');
    rig.setOutfit('bare');rig.setBodyVisible(true);
    expect(value('headSurface','clip-path')).toBe('none');
    expect(value('legSkinRight','display')).toBe('inline');
    expect(value('footSkinLeft','display')).toBe('inline');
    expect(value('magicianStaffLeft','opacity')).toBe('0');
  });
  it('fits the Chef outfit without changing facial acting, with connected sleeves and held utensils',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);const mouth=value('mouthShape','d'),hand=value('handRight','transform');
    rig.setOutfit('chef');expect(value('mouthShape','d')).toBe(mouth);expect(value('handRight','transform')).toBe(hand);
    for(const part of ['chefTorso','chefHat','chefPantsLeft','chefPantsRight','chefSleeveLeft','chefSleeveRight','chefUtensilLeft','chefUtensilRight'])expect(value(part,'opacity')).toBe('1');
    expect(value('torsoSkin','display')).toBe('none');expect(value('sportsBall','display')).toBe('none');
    for(const part of ['sportsTorso','casualTorso','casualHeadFront','capeBack','collar'])expect(value(part,'opacity')).toBe('0');
    rig.setExpression('thinking',true);expect(value('chefUtensilRight','opacity')).toBe('0');
    rig.setArmJoints('Left',{shoulder:67,elbow:-85,wrist:10},true);expect(value('chefSleeveLeft','transform')).toBe('translate(-12 4) rotate(67)');expect(value('chefSleeveBaseLeft','transform')).toBe(value('chefSleeveLeft','transform'));
    rig.setOutfit('bare');expect(value('chefTorso','opacity')).toBe('0');expect(value('chefHat','opacity')).toBe('0');expect(value('chefUtensilRight','opacity')).toBe('0');expect(value('torsoSkin','display')).toBe('inline');
  });
  it('shows Chef apron ties from Back and keeps the hat in head-only framing',()=>{
    const {rig,value,attributes}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('chef');
    expect(value('chefFrontDetails','opacity')).toBe('1');expect(value('chefBackDetails','opacity')).toBe('0');
    rig.setView(180,true);expect(value('chefFrontDetails','opacity')).toBe('0');expect(value('chefBackDetails','opacity')).toBe('1');expect(value('chefHatBack','opacity')).toBe('1');
    s.headYaw=12;s.headPitch=-7;rig.render(s);expect(value('headAccessories','transform')).toBe(value('head','transform'));
    rig.setBodyVisible(false);expect(attributes.get('viewBox')).toBe('110 0 580 590');expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');expect(value('chefHat','opacity')).toBe('1');
    rig.setOutfit('sports');expect(attributes.get('viewBox')).toBe('140 20 520 570');expect(value('chefHat','opacity')).toBe('0');rig.setBodyVisible(true);expect(value('chefPantsLeft','opacity')).toBe('0');
  });
  it('suppresses covered torso skin in Sports and restores it for other outfits',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('sports');
    for(const view of [0,180])for(const expression of ['neutral','excited','grumpy'] as const){
      rig.setView(view,true);rig.setExpression(expression,true);s.footLeftX=18;s.footRightY=-16;rig.render(s);
      expect(value('torsoSkin','display')).toBe('none');expect(value('torsoSkinShine','display')).toBe('none');
      expect(value('sportsTorso','opacity')).toBe('1');expect(value('body','display')).toBe('inline');expect(value('legLeft','transform')).toContain('translate(36 0)');
    }
    for(const outfit of ['bare','cape','casual'] as const){
      rig.setOutfit(outfit);expect(value('torsoSkin','display')).toBe('inline');expect(value('torsoSkinShine','display')).toBe('inline');
    }
  });
  it('switches a complete sports outfit with attached sleeves, front/back numbers and a grounded ball',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);
    const face=value('mouthShape','d'),hand=value('handLeft','transform');rig.setOutfit('sports');
    expect(value('mouthShape','d')).toBe(face);expect(value('handLeft','transform')).toBe(hand);
    for(const part of ['sportsTorso','sportsSleeveLeft','sportsSleeveRight','sportsShortsLeft','sportsShortsRight'])expect(value(part,'opacity')).toBe('1');
    for(const part of ['casualTorso','casualHeadBack','casualHeadFront','collar','capeBack'])expect(value(part,'opacity')).toBe('0');
    expect(value('sportsBall','display')).toBe('inline');expect(value('sportsBall','transform')).toBe('translate(645 1111)');
    s.rootY=-35;s.rootRotation=7;rig.render(s);expect(value('sportsBall','transform')).toBe('translate(645 1111)');s.rootY=0;s.rootRotation=0;
    expect(value('sportsFrontDetails','opacity')).toBe('1');expect(value('sportsBackDetails','opacity')).toBe('0');
    rig.setArmJoints('Left',{shoulder:67,elbow:-85,wrist:10},true);
    expect(value('sportsSleeveLeft','transform')).toBe('translate(-12 4) rotate(67)');expect(value('sportsSleeveBaseLeft','transform')).toBe(value('sportsSleeveLeft','transform'));
    s.footLeftX=18;s.footLeftAngle=12;rig.render(s);expect(value('legLeft','transform')).toContain('translate(36 0)');
    rig.setView(180,true);expect(value('sportsBackDetails','opacity')).toBe('1');expect(value('sportsFrontDetails','opacity')).toBe('0');expect(value('sportsBall','transform')).toBe('translate(155 1111)');
    rig.setBodyVisible(false);expect(value('sportsBall','display')).toBe('none');expect(value('body','display')).toBe('none');
    rig.setBodyVisible(true);rig.setOutfit('casual');expect(value('sportsTorso','opacity')).toBe('0');expect(value('sportsShortsLeft','opacity')).toBe('0');expect(value('sportsBall','display')).toBe('none');expect(value('casualHeadFront','opacity')).toBe('1');
  });
  it('switches complete outfits without changing the face or hand pose, including head-only mode',()=>{
    const {rig,value,attributes}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('thinking');
    const before=[value('handRight','transform'),value('mouthShape','d')];rig.setOutfit('casual');
    expect([value('handRight','transform'),value('mouthShape','d')]).toEqual(before);
    for(const part of ['casualTorso','casualHeadBack','casualHeadFront','casualSleeveLeft','casualSleeveRight'])expect(value(part,'opacity')).toBe('1');
    for(const part of ['capeBack','capeOverlay','collar','collarRear'])expect(value(part,'opacity')).toBe('0');
    rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('casualHeadFront','opacity')).toBe('1');
    expect(attributes.get('viewBox')).toBe('95 20 610 570');
    rig.setCape(true);expect(value('casualHeadFront','opacity')).toBe('0');rig.setBodyVisible(true);expect(value('casualTorso','opacity')).toBe('0');expect(value('collar','opacity')).toBe('1');
    rig.setBodyVisible(false);rig.setOutfit('bare');rig.setBodyVisible(true);expect(value('collar','opacity')).toBe('0');expect(value('casualSleeveLeft','opacity')).toBe('0');rig.setBodyVisible(false);
    expect(attributes.get('viewBox')).toBe('140 20 520 570');
  });
  it('keeps casual sleeves on the shoulder joints and headset on the tracked head in every view',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setOutfit('casual');
    rig.setArmJoints('Left',{shoulder:70,elbow:-95,wrist:10},true);
    expect(value('casualSleeveLeft','transform')).toBe('translate(-12 4) rotate(70)');
    expect(value('casualSleeveBaseLeft','transform')).toBe(value('casualSleeveLeft','transform'));
    for(const angle of [0,45,90,180,-90]){
      rig.setView(angle,true);s.headYaw=-12;s.headPitch=-6;rig.render(s);
      expect(value('headAccessories','transform')).toBe(value('head','transform'));
      for(const side of ['Left','Right'])expect(value(`headphoneFront${side}`,'transform')).toBe(value(`headphoneBack${side}`,'transform'));
      expect(value('headphoneBand','d')).toBe(value('headphoneBandShine','d'));
      expect(value('headphoneBand','d')).not.toMatch(/NaN|Infinity/);
      expect(value('armBaseLeft','transform')).toBe(value('armLeft','transform'));
    }
    rig.setView(180,true);expect(value('casualFrontDetails','opacity')).toBe('0');expect(value('casualBackDetails','opacity')).toBe('1');
  });
  it('brings kiss fingertips to the mouth, releases outward and lowers the connected arm',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('kiss',true);
    const hand=()=>value('handLeft','transform')!.match(/translate\(([^ ]+) ([^)]+)\) rotate\(([^)]+)\)/)!.slice(1).map(Number);
    const start=hand(),angle=start[2]!*Math.PI/180,tip={x:314+start[0]!-Math.sin(angle)*72,y:604+start[1]!+Math.cos(angle)*72};
    expect(Math.hypot(tip.x-416,tip.y-464)).toBeLessThan(28);
    // The old signature's reach/translation/wrist must not fight the authored gesture.
    s.armLeftX=30;s.armLeftY=-30;s.armLeftAngle=55;s.armReachLeft=1;s.armHandLeft=-50;rig.render(s);expect(hand()).toEqual(start);
    for(let i=1;i<=156;i++){s.fxPhase=i/60;rig.render(s);}expect(314+hand()[0]!).toBeGreaterThan(510);
    const frozen=value('handLeft','transform');rig.render(s);expect(value('handLeft','transform')).toBe(frozen);
    for(let i=157;i<=258;i++){s.fxPhase=i/60;rig.render(s);}expect(hand()[0]).toBeCloseTo(-116,1);expect(hand()[1]).toBeCloseTo(250,1);
  });
  it('replays the kiss from the visible hand and retains manual joint priority',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('kiss',true);
    for(let i=1;i<=156;i++){s.fxPhase=i/60;rig.render(s);}const visible=value('handLeft','transform');
    rig.setExpression('kiss');expect(value('handLeft','transform')).toBe(visible);
    rig.setArmJoints('Left',{shoulder:45,elbow:110,wrist:-20},true);const manual=value('handLeft','transform');
    for(let i=157;i<=260;i++){s.fxPhase=i/60;rig.render(s);}expect(value('handLeft','transform')).toBe(manual);
  });
  it('attaches the tissue to the paw and clears it with the sneeze expression',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('sneeze');
    expect(value('heldSneezeTissue','opacity')).toBe('1');
    const handStart=source.indexOf(':data-flame-part="`hand${side}`"'),paper=source.indexOf('data-flame-part="heldSneezeTissue"');
    expect(paper).toBeGreaterThan(handStart);expect(paper).toBeLessThan(source.indexOf(':data-flame-part="`handShape${side}`"'));
    const before=value('handRight','transform');rig.setArmJoints('Right',{shoulder:30,elbow:-140,wrist:12},true);
    expect(value('handRight','transform')).not.toBe(before);expect(value('heldSneezeTissue','opacity')).toBe('1');
    rig.setExpression('neutral');expect(value('heldSneezeTissue','opacity')).toBe('0');
  });
  it('keeps the party arm swing beside the face while retaining rhythmic movement',()=>{
    const {rig,value}=fixture(),controller=new AnimationController(s=>rig.render(s));controller.step(1/60);rig.setExpression('party',true);controller.play('dance');
    let largest=0;
    for(let i=0;i<240;i++){
      controller.step(1/60);
      for(const side of ['Left','Right'])largest=Math.max(largest,Math.abs(Number(value(`arm${side}`,'transform')!.match(/rotate\(([^ ]+)/)![1])));
    }
    expect(largest).toBeGreaterThan(5);expect(largest).toBeLessThan(20);controller.destroy();
  });
  it('paints connected forearms over the face with matching head and body coordinate frames',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;s.headYaw=-16;s.headPitch=-9;s.headRoll=5;s.bodyAngle=4;s.bodyX=7;s.bodyY=-3;rig.render(s);
    for(const expression of ['sneeze','kiss','bashful','thinking','party'] as const){
      rig.setExpression(expression);
      expect(value('faceHandOverlay','opacity')).toBe('1');
      expect(value('faceHandBody','transform')).toBe(value('body','transform'));
      expect(value('faceHandClip','transform')).toBe(value('head','transform'));
      expect(value('headContour','d')).toBeDefined();
    }
    rig.setArmJoints('Right',{shoulder:30,elbow:-140,wrist:12},true);
    expect(value('faceHandBody','transform')).toBe(value('body','transform'));
    expect(source.indexOf('data-flame-part="faceHandOverlay"')).toBeGreaterThan(source.indexOf('<g data-flame-part="head">'));
    expect(source).toContain('<use href="#f-front-arm-Left"/><use href="#f-front-arm-Right"/>');
  });
  it('keeps face-contact layering independent of the cape, hidden in head-only mode and behind rear views',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('sneeze');
    rig.setCape(false);expect(value('faceHandOverlay','opacity')).toBe('1');
    rig.setBodyVisible(false);expect(value('faceHandOverlay','display')).toBe('none');
    rig.setBodyVisible(true);expect(value('faceHandOverlay','display')).toBe('inline');
    rig.setView(180,true);expect(value('faceHandOverlay','opacity')).toBe('0');
    expect(value('armFrontRight','opacity')).toBe('1'); // The original rear-view arm is retained.
    rig.setView(0,true);expect(value('faceHandOverlay','opacity')).toBe('1');
  });
  it('tints torso, neck and all limb materials red with anger, then restores them smoothly',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);
    const colors=()=>['bodySkin0','bodySkin1','bodySkin2','bodySkin3','bodyLimb0','bodyLimb1','bodyLimb2','bodyLimb3','bodyLimb4'].map(part=>value(part,'stop-color'));
    const neutral=colors();rig.setExpression('grumpy');for(let frame=1;frame<=18;frame++){s.fxPhase=frame/60;rig.render(s);}const entering=colors();
    for(let frame=1;frame<=90;frame++){s.fxPhase=.3+frame/60;rig.render(s);}
    const angry=colors();expect(entering).not.toEqual(neutral);expect(entering).not.toEqual(angry);expect(angry.every((color,i)=>color!==neutral[i])).toBe(true);
    for(const [i,color] of angry.entries()){
      const redness=(hex:string)=>parseInt(hex.slice(1,3),16)-(parseInt(hex.slice(3,5),16)+parseInt(hex.slice(5,7),16))/2;
      expect(redness(color!)).toBeGreaterThan(redness(neutral[i]!));
    }
    // The torso stays softly flushed, rather than becoming a darker red than the face.
    expect(parseInt(angry[1]!.slice(3,5),16)).toBeGreaterThan(185);
    expect(parseInt(angry[2]!.slice(3,5),16)).toBeGreaterThan(160);
    rig.render(s);expect(colors()).toEqual(angry);rig.setExpression('neutral');expect(colors()).toEqual(angry);
    for(let frame=1;frame<=90;frame++){s.fxPhase=1.8+frame/60;rig.render(s);}expect(colors()).toEqual(neutral);
    s.reducedMotion=true;rig.render(s);rig.setExpression('grumpy');expect(colors()).toEqual(angry);rig.setExpression('happy');expect(colors()).toEqual(neutral);
  });
  it('runs separate rising sleep letters, freezes them on pause, and removes them on neutral',()=>{
    const {rig,value}=fixture(),controller=new AnimationController(s=>rig.render(s));controller.step(1/60);rig.setExpression('sleepy',true);
    const read=()=>[0,1,2].map(i=>[value(`sleepZ${i}`,'transform'),value(`sleepZ${i}`,'opacity')]);
    const first=read();for(let i=0;i<60;i++)controller.step(1/60);expect(read()).not.toEqual(first);
    controller.pause();const frozen=read();controller.step(10);expect(read()).toEqual(frozen);
    const s=makeRestState();s.reducedMotion=true;rig.render(s);const still=read();s.fxPhase=20;rig.render(s);expect(read()).toEqual(still);
    rig.setExpression('neutral',true);expect(value('sleep','opacity')).toBe('0');controller.destroy();
  });
  it('keeps the thinking hands in place with the shoulder joint inset into the torso',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('thinking');
    const wrist=(side:string)=>value(`hand${side}`,'transform')!.match(/^translate\(([^ ]+) ([^)]+)\)/)!.slice(1).map(Number);
    const left=wrist('Left'),right=wrist('Right');
    expect(314+left[0]!).toBeCloseTo(412,2);expect(486-right[0]!).toBeCloseTo(428,2);
    expect(604+left[1]!).toBeCloseTo(729,2);expect(604+right[1]!).toBeCloseTo(579,2);
    for(const side of ['Left','Right']){expect(value(`armShape${side}`,'d')).toBeTruthy();expect(value(`forearmShape${side}`,'d')).toBeTruthy();}
  });
  it('keeps solid skin beneath the shoulder fade with or without the cape',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);
    const baseStart=source.indexOf(':data-flame-part="`armBase${side}`"'),torsoStart=source.indexOf('data-flame-part="torsoSkin"');
    expect(baseStart).toBeGreaterThan(0);expect(baseStart).toBeLessThan(torsoStart);
    expect(source.slice(baseStart,source.indexOf('</g>',baseStart))).not.toContain('mask=');
    for(const cape of [true,false])for(const view of [0,45,90,180,-90])for(const expression of ['neutral','thinking','excited','happy'] as const){
      rig.setCape(cape);rig.setView(view,true);rig.setExpression(expression);
      s.armLeftAngle=25;s.armReachLeft=.5;rig.render(s);
      for(const side of ['Left','Right']){
        expect(value(`armBaseShape${side}`,'d')).toBe(value(`armShape${side}`,'d'));
        expect(value(`armBase${side}`,'transform')).toBe(value(`arm${side}`,'transform'));
        expect(value(`armBase${side}`,'opacity')).toBe(value(`arm${side}`,'opacity'));
      }
    }
    rig.setArmJoints('Left',{shoulder:90,elbow:-120,wrist:0},true);
    expect(value('armBaseShapeLeft','d')).toBe(value('armShapeLeft','d'));
    expect(value('armBaseLeft','transform')).toBe(value('armLeft','transform'));
  });
  it('rotates and stretches each arm around its fixed shoulder joint rather than the group origin',()=>{
    const {rig,value}=fixture(),s=makeRestState();
    for(const angle of [-90,0,90])for(const reach of [0,.5,1]){
      s.armLeftAngle=angle;s.armRightAngle=-angle;s.armReachLeft=reach;s.armReachRight=reach;rig.render(s);
      for(const side of ['Left','Right']){
        const match=value(`arm${side}`,'transform')!.match(/^translate\(([^ ]+) ([^)]+)\) rotate\([^ ]+ ([^ ]+) ([^)]+)\) scale\(([^ ]+) ([^)]+)\)/)!;
        const [x,y,cx,cy,mx,my]=match.slice(1).map(Number);
        expect(cx).toBe(-12*mx!);expect(cy).toBeCloseTo(4*my!,2);
        expect(x!+cx!).toBe(side==='Left'?302:498);expect(y!+cy!).toBeCloseTo(608,2);
      }
    }
  });
  it('preserves the lower skull width at both extremes of mouse tracking',()=>{
    const widths:number[]=[],rawWidths:number[]=[];
    for(const yaw of [-25,25]){
      const {rig,value}=fixture(),s=makeRestState();s.headYaw=yaw;rig.render(s);
      const coordinates=value('headContour','d')!.match(/-?\d+(?:\.\d+)?/g)!.map(Number),xs=coordinates.filter((_,i)=>i%2===0&&coordinates[i+1]!>=335);
      const scale=Number(value('head','transform')!.match(/scale\(([^ ]+)/)![1]),width=Math.max(...xs)-Math.min(...xs);rawWidths.push(width);widths.push(width*scale);
    }
    // The uncorrected signed morph squeezed the left turn by over ten percent.
    expect(rawWidths[0]!/rawWidths[1]!).toBeLessThan(.91);
    expect(widths[0]!/widths[1]!).toBeGreaterThan(.97);expect(widths[0]!/widths[1]!).toBeLessThan(1.03);
    for(const view of [0,40,90,180,270]){
      expect(flameTrackingVolume(view,0)).toBe(1);
      let previous=flameTrackingVolume(view,-14.5);
      for(let i=1;i<=290;i++){const next=flameTrackingVolume(view,-14.5+i*.1);expect(Math.abs(next-previous)).toBeLessThan(.007);expect(next).toBeGreaterThan(.79);expect(next).toBeLessThan(1.26);previous=next;}
    }
  });
  it('looks down with the head and complete face, while eye-only tracking leaves the head still',()=>{
    const sample=(mode:'eyes'|'head',y:number)=>{
      const {rig,value}=fixture(),controller=new AnimationController(s=>rig.render(s));configureFlameTracking(controller,mode);controller.lookAt(0,y);
      for(let i=0;i<180;i++)controller.step(1/60);
      const result={head:value('head','transform')!,face:value('face','transform')!,pupil:value('pupilLeft','transform')!,pitch:controller.state.headPitch};controller.destroy();return result;
    };
    const down=sample('head',1),up=sample('head',-1),eyes=sample('eyes',1);
    const shift=(transform:string)=>Number(transform.match(/^translate\(0 ([^)]+)\)/)![1]);
    expect(down.pitch).toBeLessThan(-11);expect(shift(down.face)).toBeGreaterThan(18);expect(shift(up.face)).toBeLessThan(-18);
    expect(Number(down.head.match(/scale\([^ ]+ ([^)]+)\)/)![1])).toBeLessThan(.97);
    expect(eyes.pitch).toBe(0);expect(shift(eyes.face)).toBe(0);expect(eyes.pupil).toContain(' 10)');
    expect(down.pupil).toContain(' 10)');
  });
  it('draws the reference grin as one rounded tooth silhouette with closed happy eyes and raised brows',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('grin',true);
    expect(value('mouthShape','fill')).toBe('#fffaf3');expect(value('mouthOpen','opacity')).toBe('1');
    expect(value('mouthClosed','opacity')).toBe('0');expect(value('tongue','opacity')).toBe('0');
    expect(value('grinTeeth','opacity')).toBe('1');expect(value('mouthClip','d')).toBe(value('mouthShape','d'));
    for(const side of ['Left','Right']){
      expect(value(`eyeNormal${side}`,'opacity')).toBe('0');expect(value(`eyeClosed${side}`,'opacity')).toBe('1');
      expect(Number(value(`brow${side}`,'opacity'))).toBeGreaterThan(.7);
      expect(value(`brow${side}`,'d')).toBe('M-36 -113 Q0 -150 36 -113');
    }
    rig.setExpression('neutral',true);expect(value('grinTeeth','opacity')).toBe('0');
    expect(value('mouthClosed','opacity')).toBe('1');
    rig.setExpression('happy',true);expect(value('mouthShape','fill')).toBe('#291022');expect(value('tongue','opacity')).toBe('1');
  });
  it('keeps proud as a clean closed smile, including after a soft transition from an open mouth',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('proud',true);
    for(const mouth of [0,.06,.5,1]){
      s.mouthOpen=mouth;rig.render(s);expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');
    }
    expect(value('mouthClosed','d')).toBe('M-28 -2 Q0 27 28 -2');
    rig.setExpression('happy',true);expect(value('mouthOpen','opacity')).toBe('1');rig.setExpression('proud');
    for(let frame=1;frame<=240;frame++){s.fxPhase=frame/60;rig.render(s);}
    expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');
  });
  it('uses a single small closed frown for sadness without the translucent mouth and tongue',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('sad',true);
    for(const mouth of [0,.5,1]){s.mouthOpen=mouth;rig.render(s);expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');}
    expect(value('mouthClosed','d')).toBe('M-23 2 Q0 -19 23 2');
    rig.setExpression('happy',true);expect(value('mouthOpen','opacity')).toBe('1');
    rig.setExpression('neutral',true);expect(value('mouthClosed','d')).toBe('M-28 -1.3 Q0 17.55 28 -1.3');
  });
  it('never overlays open and closed mouths through closing, reopening or an interrupted switch',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);
    const pairs=[['love','sad'],['happy','thinking'],['surprised','proud'],['sad','love'],['thinking','happy'],['grin','neutral'],['laugh','grin'],['grin','sad']] as const;
    for(const [from,to] of pairs){
      rig.setExpression(from,true);rig.setExpression(to);
      for(let frame=1;frame<=150;frame++){
        s.fxPhase+=1/120;rig.render(s);
        const open=Number(value('mouthOpen','opacity')),closed=Number(value('mouthClosed','opacity'));
        expect([0,1]).toContain(open);expect(open+closed).toBe(1);
        expect(value('mouthClip','d')).toBe(value('mouthShape','d'));
        if(closed===1)expect(value('tongue','opacity')).toBe('0');
        if(frame===35&&to==='sad')rig.setExpression('thinking');
      }
      const frozen=[value('mouthShape','d'),value('mouthOpen','opacity'),value('mouthClosed','opacity')];rig.render(s);
      expect([value('mouthShape','d'),value('mouthOpen','opacity'),value('mouthClosed','opacity')]).toEqual(frozen);
    }
  });
  it('forms tears, drops them downwards, fades before recycling and staggers the eyes',()=>{
    const period=1.85,forming=flameTearPose(period*.06),early=flameTearPose(period*.2),late=flameTearPose(period*.8),end=flameTearPose(period*.999);
    expect(forming.opacity).toBeGreaterThan(0);expect(forming.opacity).toBeLessThan(early.opacity);
    expect(late.y).toBeGreaterThan(early.y+30);expect(late.opacity).toBeLessThan(early.opacity);expect(end.opacity).toBeLessThan(.001);
    expect(flameTearPose(period).opacity).toBe(0);expect(flameTearPose(period).y).toBe(72);
    expect(flameTearPose(period*1.2).y).toBeCloseTo(early.y,8);expect(flameTearPose(period*1.2).opacity).toBeCloseTo(early.opacity,8);
    expect(flameTearPose(.4,true)).not.toEqual(flameTearPose(.4));
    expect(flameTearPose(NaN)).toEqual(flameTearPose(0));
    let previous=flameTearPose(0),maxStep=0;
    for(let frame=1;frame<=444;frame++){
      const next=flameTearPose(frame/120);maxStep=Math.max(maxStep,Math.abs(next.opacity-previous.opacity));
      if(next.y<previous.y){expect(previous.opacity).toBeLessThan(.001);expect(next.opacity).toBeLessThan(.01);}
      previous=next;
    }
    expect(maxStep).toBeLessThan(.06);
  });
  it('runs tears on the pausable controller clock and keeps reduced motion readable',()=>{
    const {rig,value}=fixture(),controller=new AnimationController(s=>rig.render(s));
    controller.step(1/60);rig.setExpression('sad',true);
    const first=value('tearLeft','transform');for(let i=0;i<60;i++)controller.step(1/60);
    expect(value('tearLeft','transform')).not.toBe(first);expect(value('tearRight','transform')).not.toBe(value('tearLeft','transform'));
    controller.pause();const frozen=[value('tearLeft','transform'),value('tearLeft','opacity')];controller.step(.5);
    expect([value('tearLeft','transform'),value('tearLeft','opacity')]).toEqual(frozen);
    const s=makeRestState();s.reducedMotion=true;rig.render(s);const still=value('tearLeft','transform');s.fxPhase=12;rig.render(s);
    expect(value('tearLeft','transform')).toBe(still);expect(value('tearLeft','opacity')).toBe('1');
    rig.setExpression('neutral',true);expect(value('tearLeft','opacity')).toBe('0');expect(value('tearRight','opacity')).toBe('0');controller.destroy();
  });
  it('renders breathing through continuous scale values rather than one-percent stairs',()=>{
    const {rig,value}=fixture(),controller=new AnimationController(s=>rig.render(s)),bodyX=new Set<number>(),bodyY=new Set<number>(),headY=new Set<number>();
    let previous:number|undefined,maxStep=0;
    for(let frame=0;frame<480;frame++){
      controller.step(1/60);
      const body=value('body','transform')!.match(/scale\(([^ ]+) ([^)]+)\)/)!,head=value('head','transform')!.match(/scale\(([^ ]+) ([^)]+)\)/)!;
      const x=Number(body[1]),y=Number(body[2]);bodyX.add(x);bodyY.add(y);headY.add(Number(head[2]));
      if(previous!==undefined)maxStep=Math.max(maxStep,Math.abs(y-previous));previous=y;
    }
    expect(maxStep).toBeLessThan(.0006);expect(bodyY.size).toBeGreaterThan(300);expect(bodyX.size).toBeGreaterThan(150);expect(headY.size).toBeGreaterThan(150);
    controller.pause();const frozen=value('body','transform');controller.step(1/60);expect(value('body','transform')).toBe(frozen);controller.destroy();
  });
  it('closes the aperture onto the same moving lid instead of popping a detached happy arc',()=>{
    const {rig,value}=fixture(),s=makeRestState();let previousGap=Infinity;
    for(const openness of [1,.8,.5,.2,.1,0]){
      s.eyeOpen=openness;rig.render(s);const clip=value('eyeClipLeft','d')!,lid=value('eyeClosedLeft','d')!;
      expect(clip.startsWith(lid+' L')).toBe(true);
      const coordinates=clip.match(/-?\d+(?:\.\d+)?/g)!.map(Number),gap=coordinates[9]!-coordinates[3]!;
      expect(gap).toBeLessThanOrEqual(previousGap);previousGap=gap;
    }
    expect(previousGap).toBe(0);expect(value('eyeNormalLeft','opacity')).toBe('0');expect(value('eyeClosedLeft','opacity')).toBe('1');
    expect(Number(value('eyeClosedLeft','d')!.match(/Q0 (-?\d+(?:\.\d+)?)/)![1])).toBeGreaterThan(0);
    expect(value('eyeClosedLeft','stroke-width')).toBe('8');
    s.reducedMotion=true;rig.setExpression('happy');rig.render(s);expect(Number(value('eyeClosedLeft','d')!.match(/Q0 (-?\d+(?:\.\d+)?)/)![1])).toBeLessThan(0);
    expect(value('eyeClosedLeft','stroke-width')).toBe('17');
  });
  it('keeps a complete shared-clock blink continuous through closure and reopening',()=>{
    const {rig,value}=fixture(),idle=new IdleAnimations(()=>.5);let previous:number[]|undefined,maxLidStep=0,maxAlphaStep=0,previousAlpha=0,minIris=1;
    for(let i=0;i<=72;i++){
      const s=makeRestState();s.fxPhase=2.4+i/240;idle.apply(s,s.fxPhase,false);rig.render(s);
      const lid=value('eyeClosedLeft','d')!.match(/-?\d+(?:\.\d+)?/g)!.map(Number),alpha=Number(value('eyeClosedLeft','opacity'));
      if(previous)maxLidStep=Math.max(maxLidStep,...lid.map((n,j)=>Math.abs(n-previous![j]!)));
      maxAlphaStep=Math.max(maxAlphaStep,Math.abs(alpha-previousAlpha));minIris=Math.min(minIris,Number(value('eyeNormalLeft','opacity')));previous=lid;previousAlpha=alpha;
    }
    expect(minIris).toBeLessThan(.01);expect(maxLidStep).toBeLessThan(8);expect(maxAlphaStep).toBeLessThan(.18);
    expect(value('eyeNormalLeft','opacity')).toBe('1');expect(value('eyeClosedLeft','opacity')).toBe('0');
  });
  it('keeps the default mouth closed during idle and body actions, and opens it for an expressive face',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;
    for(const mouth of [0,.06,.5,1]){s.mouthOpen=mouth;rig.render(s);expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');}
    rig.setExpression('happy');expect(value('mouthOpen','opacity')).toBe('1');rig.setExpression('neutral');expect(value('mouthOpen','opacity')).toBe('0');
  });
  it('keeps visible flame motion above the fixed face and freezes it for reduced motion',()=>{
    const pairs=(path:string)=>{const numbers=path.match(/-?\d+(?:\.\d+)?/g)!.map(Number);return numbers.filter((_,i)=>i%2===0).map((x,i)=>[x,numbers[i*2+1]!] as const);};
    const rest=pairs(flameHeadGeometry().outline);
    for(const time of [.2,.7,1.4,3,8]){
      const animated=flameHeadGeometry(time),points=pairs(animated.outline);expect(animated.outline).not.toBe(flameHeadGeometry().outline);
      for(let i=0;i<rest.length;i++){expect(Math.abs(points[i]![0]-rest[i]![0])).toBeLessThan(36);expect(Math.abs(points[i]![1]-rest[i]![1])).toBeLessThan(11);if(rest[i]![1]>=335)expect(points[i]).toEqual(rest[i]);}
      expect(flameHeadGeometry(time,true)).toEqual(flameHeadGeometry(0,true));
    }
  });
  it('keeps the moving flame paint and clipping on the same controller clock',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);const first=value('headContour','d');s.fxPhase=.7;rig.render(s);
    // Paint and clip attachments share the definition (source contract above).
    expect(value('headContour','d')).not.toBe(first);
    const frozen=value('flameSweep','d');rig.render(s);expect(value('flameSweep','d')).toBe(frozen);s.reducedMotion=true;rig.render(s);expect(value('headContour','d')).toBe(first);
  });
  it('keeps the gentle flame bend slow and its light bounded without moving the face',()=>{
    const pairs=(path:string)=>path.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
    let previous=pairs(flameHeadGeometry().outline),maxFrameStep=0;
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);const face=value('eyeLeft','transform');
    for(let i=1;i<=600;i++){
      const time=i/60,flame=flameHeadGeometry(time),points=pairs(flame.outline);
      maxFrameStep=Math.max(maxFrameStep,...points.map((coordinate,j)=>Math.abs(coordinate-previous[j]!)));previous=points;
      expect(flame.glow).toBeGreaterThan(.14);expect(flame.glow).toBeLessThan(.32);expect(flame.flowOpacity).toBeGreaterThan(.15);expect(flame.flowOpacity).toBeLessThan(.31);
      s.fxPhase=time;rig.render(s);expect(value('eyeLeft','transform')).toBe(face);
    }
    expect(maxFrameStep).toBeLessThan(1.2);
    const frozen=value('flameFlow','d'),light=value('flameAura','opacity');rig.render(s);expect(value('flameFlow','d')).toBe(frozen);expect(value('flameAura','opacity')).toBe(light);
    s.reducedMotion=true;rig.render(s);expect(value('flameAura','opacity')).toBe('0.18');expect(value('flameFlow','d')).toBe(flameHeadGeometry().flow);
  });
  it('tracks eyes alone or eyes plus head without freezing eye motion in either mode',()=>{
    const controller=new AnimationController(()=>{});configureFlameTracking(controller,'eyes');controller.lookAt(.8,-.6);
    for(let i=0;i<120;i++)controller.step(1/60);
    expect(controller.state.gazeX).toBeGreaterThan(.7);expect(controller.state.gazeY).toBeLessThan(-.5);expect(controller.state.headYaw).toBe(0);expect(controller.state.headPitch).toBe(0);
    configureFlameTracking(controller,'head');for(let i=0;i<120;i++)controller.step(1/60);
    expect(controller.state.headYaw).toBeGreaterThan(15);expect(controller.state.headPitch).toBeGreaterThan(5);
    configureFlameTracking(controller,'eyes');for(let i=0;i<120;i++)controller.step(1/60);expect(Math.abs(controller.state.headYaw)).toBeLessThan(.01);expect(controller.state.gazeX).toBeGreaterThan(.7);
    configureFlameTracking(controller,'off');for(let i=0;i<120;i++)controller.step(1/60);expect(Math.abs(controller.state.gazeX)).toBeLessThan(.01);expect(Math.abs(controller.state.gazeY)).toBeLessThan(.01);expect(Math.abs(controller.state.headYaw)).toBeLessThan(.01);
    configureFlameTracking(controller,'head');controller.lookAt(-.8,.6);for(let i=0;i<120;i++)controller.step(1/60);expect(controller.state.headYaw).toBeLessThan(-15);controller.destroy();
  });
  it('has a readable tip excursion and rising light, with an effective strength control',()=>{
    const {rig,value}=fixture(),s=makeRestState(),tipX:number[]=[],rest=flameHeadGeometry().outline.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
    let tipIndex=1;for(let i=3;i<rest.length;i+=2)if(rest[i]!<rest[tipIndex]!)tipIndex=i;
    for(let i=0;i<=240;i++){const flame=flameHeadGeometry(i/30),coordinates=flame.outline.match(/-?\d+(?:\.\d+)?/g)!.map(Number);tipX.push(coordinates[tipIndex-1]!);}
    expect(Math.max(...tipX)-Math.min(...tipX)).toBeGreaterThan(35);
    const early=flameHeadGeometry(.8).currents[0]!,later=flameHeadGeometry(1.6).currents[0]!;
    expect(Number(later.position.split(' ')[1])).toBeLessThan(Number(early.position.split(' ')[1]));expect(later.opacity).toBeGreaterThan(.2);
    rig.render(s);rig.setFlameStrength(0);const still=value('headContour','d');s.fxPhase=2;rig.render(s);expect(value('headContour','d')).toBe(still);expect(value('flameCurrent0','opacity')).toBe('0');
    rig.setFlameStrength(1);expect(value('headContour','d')).not.toBe(still);expect(Number(value('flameCurrent0','opacity'))).toBeGreaterThan(0);
    s.reducedMotion=true;rig.render(s);expect(value('headContour','d')).toBe(still);expect(value('flameCurrent0','opacity')).toBe('0');
  });
  it('maps the flame face center and off-stage pointer positions to bounded gaze targets',()=>{
    expect(flameGazeAt(420,393)).toEqual({x:0,y:0});expect(flameGazeAt(-1000,2000)).toEqual({x:-1,y:1});expect(flameGazeAt(NaN,Infinity)).toEqual({x:0,y:0});
  });
  it('turns the curl, outline and flame paint together with mirrored rear and noncollapsed profiles',()=>{
    const points=(path:string)=>path.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
    for(const time of [0,1.3]){
      const front=flameHeadGeometry(time,false,1,0),back=flameHeadGeometry(time,false,1,180),right=flameHeadGeometry(time,false,1,90),left=flameHeadGeometry(time,false,1,270);
      for(const part of ['outline','sweep','highlight','curl','flow'] as const){
        const a=points(front[part]),b=points(back[part]),c=points(right[part]),d=points(left[part]);
        for(let i=0;i<a.length;i++){expect(b[i]).toBeCloseTo(i%2?a[i]!:800-a[i]!,2);expect(d[i]).toBeCloseTo(i%2?c[i]!:800-c[i]!,2);}
      }
      const profile=points(right.outline).filter((_,i)=>i%2===0);expect(Math.max(...profile)-Math.min(...profile)).toBeGreaterThan(350);
      expect(right.outline).not.toBe(front.outline);expect(back.outline).not.toBe(front.outline);
    }
    const before=points(flameHeadGeometry(0,false,0,89.9).outline),after=points(flameHeadGeometry(0,false,0,90.1).outline);
    expect(Math.max(...after.map((coordinate,i)=>Math.abs(coordinate-before[i]!)))).toBeLessThan(.1);
  });
  it('uses the head yaw for flame perspective and preserves a selected view through pause and reduced motion',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);const front=value('headContour','d');s.headYaw=20;rig.render(s);expect(value('headContour','d')).not.toBe(front);
    s.headYaw=0;s.reducedMotion=true;rig.setView(180);rig.render(s);
    expect(value('headContour','d')).toBe(flameHeadGeometry(0,true,1,180).outline);expect(value('eyeLeft','opacity')).toBe('0');
    expect(value('flamePaint','x1')).toBe('1');expect(value('flamePaint','x2')).toBe('0');
    const frozen=value('headContour','d');rig.render(s);expect(value('headContour','d')).toBe(frozen);
    rig.setView(0);expect(value('headContour','d')).toBe(front);
  });
  it('retains a near eye at either side and hides the entire face behind the head',()=>{
    expect(projectFace(0).visibility).toBe(1);
    expect(projectFace(40).leftVisibility).toBe(1);expect(projectFace(320).rightVisibility).toBe(1);
    expect(projectFace(40).nearEyeWidth).toBeGreaterThan(.8);expect(projectFace(40).farEyeWidth).toBeLessThan(.45);
    expect(projectFace(90).leftVisibility).toBe(1);expect(projectFace(90).rightVisibility).toBe(0);
    expect(projectFace(270).rightVisibility).toBe(1);expect(projectFace(270).leftVisibility).toBe(0);
    expect(projectFace(180).visibility).toBe(0);
  });
  it('bounds projected face and body dimensions throughout a full turn',()=>{
    for(let angle=-360;angle<=720;angle+=3){const p=projectFace(angle);expect(p.eyeWidth).toBeGreaterThanOrEqual(.43);expect(p.bodyWidth).toBeGreaterThanOrEqual(.67);expect(p.headWidth).toBeGreaterThanOrEqual(.82);for(const value of Object.values(p))expect(Number.isFinite(value)).toBe(true);}
  });
  it('freezes face blending and turn springs when the controller clock does not advance',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();rig.render(s);rig.setView(90);rig.setExpression('grumpy');
    const before=[...nodes].map(([name,node])=>[name,[...node.values]]);for(let i=0;i<30;i++)rig.render(s);
    expect([...nodes].map(([name,node])=>[name,[...node.values]])).toEqual(before);
    s.fxPhase=.05;rig.render(s);expect([...nodes].map(([name,node])=>[name,[...node.values]])).not.toEqual(before);
  });
  it('gives expression switches a gradual handover and settles within a second',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('grumpy');s.fxPhase=.05;rig.render(s);
    expect(Number(value('heat','opacity'))).toBeGreaterThan(0);expect(Number(value('heat','opacity'))).toBeLessThan(.15);
    for(let i=2;i<=20;i++){s.fxPhase=i*.05;rig.render(s);}expect(Number(value('heat','opacity'))).toBeGreaterThan(.48);
  });
  it('speeds the angry flame without a phase jump, with the lower face still anchored',()=>{
    const calm=fixture(),angry=fixture(),s=makeRestState(),coordinates=(path:string)=>path.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
    calm.rig.render(s);angry.rig.render(s);angry.rig.setExpression('grumpy',true);
    const rest=coordinates(calm.value('headContour','d')!);let top=1;for(let i=3;i<rest.length;i+=2)if(rest[i]!<rest[top]!)top=i;
    let calmPrevious=rest[top-1]!,angryPrevious=calmPrevious,calmTravel=0,angryTravel=0;
    for(let frame=1;frame<=960;frame++){
      s.fxPhase=frame/120;calm.rig.render(s);angry.rig.render(s);
      const a=coordinates(calm.value('headContour','d')!),b=coordinates(angry.value('headContour','d')!);
      calmTravel+=Math.abs(a[top-1]!-calmPrevious);angryTravel+=Math.abs(b[top-1]!-angryPrevious);calmPrevious=a[top-1]!;angryPrevious=b[top-1]!;
      for(let i=1;i<rest.length;i+=2)if(rest[i]!>=335){expect(b[i]).toBe(rest[i]);expect(b[i-1]).toBe(rest[i-1]);}
    }
    expect(angryTravel).toBeGreaterThan(calmTravel*1.6);
    let previous=coordinates(angry.value('headContour','d')!);angry.rig.setExpression('neutral',true);
    expect(coordinates(angry.value('headContour','d')!)).toEqual(previous);
    for(let frame=1;frame<=120;frame++){
      s.fxPhase=8+frame/120;angry.rig.render(s);const next=coordinates(angry.value('headContour','d')!);
      expect(Math.max(...next.map((v,i)=>Math.abs(v-previous[i]!)))).toBeLessThan(1.5);previous=next;
    }
    expect(angry.value('heat','opacity')).toBe('0');expect(angry.value('anger','opacity')).toBe('0');expect(angry.value('steam','opacity')).toBe('0');
  },30_000);
  it('freezes angry wisps and flame on pause, keeps reduced motion static, and respects zero flame strength',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('grumpy',true);
    s.fxPhase=.5;rig.render(s);const snapshot=()=>[value('steam0','transform'),value('steam0','opacity'),value('headContour','d')];const first=snapshot();
    rig.render(s);expect(snapshot()).toEqual(first);s.fxPhase=.7;rig.render(s);expect(snapshot()).not.toEqual(first);
    expect(value('steam0','transform')).not.toBe(value('steam2','transform'));expect(value('heat','opacity')).toBe('0.5');
    rig.setFlameStrength(0);const still=value('headContour','d');s.fxPhase=1;rig.render(s);expect(value('headContour','d')).toBe(still);
    rig.setFlameStrength(1);s.reducedMotion=true;rig.render(s);const reduced=snapshot();s.fxPhase=3;rig.render(s);expect(snapshot()).toEqual(reduced);expect(value('steam0','opacity')).toBe('0.7');
    expect(value('steam2','opacity')).toBe('0');rig.setExpression('neutral',true);expect(value('steam','opacity')).toBe('0');
  });
  it('snaps readable reduced-motion expressions and removes ornaments from rear views',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('sad');expect(value('tearLeft','opacity')).toBe('1');rig.setView(180);
    expect(value('eyeLeft','opacity')).toBe('0');expect(value('mouth','opacity')).toBe('0');expect(value('chestMount','opacity')).toBe('0');expect(value('capeOverlay','opacity')).toBe('1');
    rig.setCape(false);for(const part of ['capeBack','capeOverlay','collar','collarRear'])expect(value(part,'opacity')).toBe('0');
  });
  it('keeps glossy eyes behind love hearts and gives thinking two open upward-looking eyes',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('love');
    expect(value('eyeNormalLeft','opacity')).toBe('1');expect(value('eyeHeartLeft','opacity')).toBe('1');
    rig.setExpression('thinking');
    for(const side of ['Left','Right']){expect(value(`eyeClosed${side}`,'opacity')).toBe('0');expect(value(`eyeNormal${side}`,'opacity')).toBe('1');expect(value(`pupil${side}`,'transform')).toBe('translate(7 -13)');}
    expect(value('eyeClipLeft','d')).not.toBe(value('eyeClipRight','d'));expect(value('browLeft','d')).not.toBe(value('browRight','d'));expect(value('mouthOpen','opacity')).toBe('0');
    expect(value('handRight','transform')).toContain('translate(58 -25)');
  });
  it('keeps mouth clipping synchronized for every authored expression and restores neutral',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);const original=value('mouthShape','d');
    for(const expression of flameExpressions){rig.setExpression(expression);expect(value('mouthClip','d')).toBe(value('mouthShape','d'));}
    rig.setExpression('neutral');expect(value('mouthShape','d')).toBe(original);
  });
  it('anchors the shoulder while the hand follows the same connected arm transform',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);const hand=value('handLeft','transform');s.armLeftAngle=80;s.armReachLeft=.8;rig.render(s);
    expect(value('armLeft','transform')).toMatch(/^translate\(314 603.36\) rotate\(104 -12 4.64\)/);expect(value('handLeft','transform')).toBe(hand);
  });
  it('opens both arms outwards when excited rather than crossing them into the torso',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression('excited');
    expect(value('handLeft','transform')).toContain('translate(-162 -35)');expect(value('handRight','transform')).toContain('translate(-162 -35)');
    expect(value('armLeft','transform')).toContain('scale(1 ');expect(value('armRight','transform')).toContain('scale(-1 ');
    for(const side of ['Left','Right']){expect(Number(value(`elbowJoint${side}`,'cy'))).toBeGreaterThan(40);expect(Number(value(`wristJoint${side}`,'cy'))).toBeLessThan(0);expect(value(`armFront${side}`,'transform')).toBe(value(`arm${side}`,'transform'));}
  });
  it.each(['happy','surprised','love','sleepy'] as const)('keeps %s hands in their intended acting region',expression=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);rig.setExpression(expression);
    for(const side of ['Left','Right']){
      const x=Number(value(`wristJoint${side}`,'cx')),y=Number(value(`wristJoint${side}`,'cy')),elbowY=Number(value(`elbowJoint${side}`,'cy'));
      const rotation=Number(value(`hand${side}`,'transform')!.match(/rotate\(([^)]+)\)/)![1]);
      if(expression==='happy'){expect(x).toBeLessThan(-180);expect(y).toBeGreaterThan(60);expect(elbowY).toBeGreaterThan(y);}
      if(expression==='surprised'){expect(x).toBeLessThan(-120);expect(y).toBeLessThan(0);expect(elbowY).toBeGreaterThan(60);expect(rotation).toBeGreaterThan(150);expect(rotation).toBeLessThan(190);}
      if(expression==='love'){expect(x).toBeGreaterThan(0);expect(x).toBeLessThan(40);expect(y).toBeGreaterThan(70);expect(rotation).toBeLessThan(-110);expect(rotation).toBeGreaterThan(-145);}
      if(expression==='sleepy'){expect(y).toBeGreaterThan(200);expect(y).toBeGreaterThan(elbowY);expect(Math.abs(rotation)).toBeLessThan(35);}
    }
  });
  it('gives every held expression distinct connected arms and restores the neutral pose',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);const rest=value('armShapeLeft','d'),poses=new Set<string>();
    for(const expression of flameExpressions){
      rig.setExpression(expression);poses.add(value('handLeft','transform')!+value('handRight','transform'));
      for(const side of ['Left','Right']){
        const end=value(`hand${side}`,'transform')!.match(/^translate\(([^)]+)\)/)![1]!;
        expect(end).toBe(`${value(`wristJoint${side}`,'cx')} ${value(`wristJoint${side}`,'cy')}`);
        expect(value(`jointLine${side}`,'d')).toContain(`L${end}`);
        expect(value(`armShine${side}`,'d')).not.toMatch(/NaN|Infinity/);
      }
    }
    expect(poses.size).toBe(flameExpressions.length);rig.setExpression('neutral');expect(value('armShapeLeft','d')).toBe(rest);
  });
  it('maps the existing arm translation and elbow channels to the connected hand and sleeve',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);const rest=value('armShapeRight','d');
    s.armRightX=-20;s.armRightY=-30;rig.render(s);
    expect(value('handRight','transform')).toContain('translate(-80 196)');expect(value('armShapeRight','d')).not.toBe(rest);
    s.armBendRight=.5;rig.render(s);expect(value('handRight','transform')).not.toContain('translate(-80 196)');expect(value('jointLineRight','d')).toContain(`L${value('wristJointRight','cx')} ${value('wristJointRight','cy')}`);
  });
  it('controls a real elbow independently on either arm and keeps manual joints through expressions',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);const right=value('handRight','transform');
    rig.setArmJoints('Left',{shoulder:45,elbow:110,wrist:-20},true);
    const manual=value('handLeft','transform');expect(value('handRight','transform')).toBe(right);expect(manual).toContain('rotate(-85)');
    s.armLeftAngle=80;s.armLeftX=40;s.armHandLeft=30;rig.setExpression('excited',true);rig.render(s);
    expect(value('handLeft','transform')).toBe(manual);expect(value('armLeft','transform')).toContain('rotate(0 -12 4)');
    rig.setArmJoints('Left',null);for(let i=1;i<=180;i++){s.fxPhase=i/60;rig.render(s);}
    expect(value('armLeft','transform')).toContain('rotate(104 -12 4)');expect(value('handLeft','transform')).not.toBe(manual);
    rig.setJointGuides(true);expect(value('jointsLeft','opacity')).toBe('1');expect(value('jointsRight','opacity')).toBe('1');
    rig.resetArmJoints();expect(value('jointsLeft','opacity')).toBe('0');
  });
  it('edits joint poses while paused, freezes them on the same phase and snaps reduced-motion input',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setArmJoints('Right',{shoulder:90,elbow:120,wrist:15},true);
    const held=[value('handRight','transform'),value('armShapeRight','d')];rig.render(s);expect([value('handRight','transform'),value('armShapeRight','d')]).toEqual(held);
    s.reducedMotion=true;rig.render(s);rig.setArmJoints('Right',{shoulder:-70,elbow:-90,wrist:-35});expect(value('handRight','transform')).toContain('rotate(-15)');
    expect(value('handRight','transform')).not.toBe(held[0]);
  });
  it('blends the thinking hands softly, freezes on pause and keeps a quiet held performance',()=>{
    const {rig,value}=fixture(),s=makeRestState();rig.render(s);rig.setExpression('thinking');
    const read=()=>value('handRight','transform')!.match(/^translate\(([^ ]+) ([^)]+)\)/)!.slice(1).map(Number);
    let previous=read(),maxStep=0;const holds=new Set<string>();
    for(let frame=1;frame<=240;frame++){
      s.fxPhase=frame/60;rig.render(s);const next=read();maxStep=Math.max(maxStep,Math.hypot(next[0]!-previous[0]!,next[1]!-previous[1]!));previous=next;
      if(frame>180)holds.add(value('handRight','transform')!);
    }
    expect(maxStep).toBeLessThan(25);expect(holds.size).toBeGreaterThan(30);expect(previous[1]).toBeLessThan(0);
    const frozen=[value('handRight','transform'),value('armShapeRight','d')];rig.render(s);expect([value('handRight','transform'),value('armShapeRight','d')]).toEqual(frozen);
    s.reducedMotion=true;rig.render(s);const still=value('handRight','transform');s.fxPhase=20;rig.render(s);expect(value('handRight','transform')).toBe(still);
  });
  it('keeps automatic palms aligned with the forearm and uses distinct open/relaxed shapes',()=>{
    const {rig,value}=fixture(),s=makeRestState();s.reducedMotion=true;rig.render(s);const relaxed=value('handShapeLeft','d');
    for(const expression of flameExpressions){
      rig.setExpression(expression);
      for(const side of ['Left','Right']){
        const dx=Number(value(`wristJoint${side}`,'cx'))-Number(value(`elbowJoint${side}`,'cx')),dy=Number(value(`wristJoint${side}`,'cy'))-Number(value(`elbowJoint${side}`,'cy'));
        const forearm=Math.atan2(-dx,dy)*180/Math.PI,wrist=Number(value(`hand${side}`,'transform')!.match(/rotate\(([^)]+)\)/)![1]),offset=((wrist-forearm+540)%360)-180;
        expect(Math.abs(offset)).toBeLessThan(35.1);expect(value(`handShape${side}`,'d')).not.toMatch(/NaN|Infinity/);
      }
    }
    rig.setExpression('excited');expect(value('handShapeLeft','d')).not.toBe(relaxed);
    rig.setExpression('neutral');expect(value('handShapeLeft','d')).toBe(relaxed);
  });
  it.each(['wave','walk','happyBounce','magicWish'] as const)('renders %s from the existing controller without invalid geometry',action=>{
    const {rig,nodes,value}=fixture();const controller=new AnimationController(s=>rig.render(s));controller.play(action);const frames=new Set<string>();let wish=false;
    for(let i=0;i<180;i++){controller.step(1/60);frames.add(value('armLeft','transform')!+value('legLeft','transform'));wish ||= Number(value('wish','opacity'))>0;for(const node of nodes.values())for(const attr of node.values.values())expect(attr).not.toMatch(/NaN|Infinity|undefined/);}
    expect(frames.size).toBeGreaterThan(5);if(action==='magicWish')expect(wish).toBe(true);controller.destroy();
  });
});
