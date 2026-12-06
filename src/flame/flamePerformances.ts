import type {BehaviorName,EmotionName} from '../character/characterTypes';
import type {FlameFace} from './flameDesign';
import type {FlameArmPose} from './flameArms';

export const flamePerformanceNames=['dizzy','sneeze','kiss','bashful','frightened','heartbroken','bored','triumphant','inspired','focused','enchanted','party','whistle'] as const;
export type FlamePerformanceName=typeof flamePerformanceNames[number];
interface Performance{label:string;detail:string;emotion?:EmotionName;reaction?:BehaviorName;face:Partial<FlameFace>;arms:readonly [FlameArmPose,FlameArmPose];enter:number;hold:number;exit:number}
const arm=(x=-94,y=250,wrist=0,bendSide=1):FlameArmPose=>({x,y,wrist,bendSide,elbowX:-110,elbowY:140});
export const flamePerformances:Record<FlamePerformanceName,Performance>={
  dizzy:{label:'دايخ',detail:'عين دوّامة ومدار نجوم واتزان ضايع',emotion:'dizzy',face:{open:.96,mouth:.24,round:1,smile:0,tilt:0},arms:[arm(-180,150,-8,-1),arm(-150,110,10,-1)],enter:1.4,hold:4.6,exit:1.8},
  sneeze:{label:'آتـشو!',detail:'شهيق وعطسة ومنديل ونفخة هوا',reaction:'sneeze',face:{open:.94,mouth:.12,round:1,brow:-4},arms:[arm(-75,220),arm(65,-30,8)],enter:.8,hold:3.5,exit:1.5},
  kiss:{label:'بوسة طايرة',detail:'بوسة من الكف وقلب يطير بعيد',reaction:'blowKiss',face:{open:.88,mouth:.16,round:1,smile:0,tilt:-6},arms:[arm(145,-65,-22),arm(-70,225,8)],enter:.95,hold:3.6,exit:1.5},
  bashful:{label:'خجلان',detail:'خدود مورّدة ونظرة مكسوفة وبتلات',emotion:'bashful',face:{open:.88,mouth:0,smile:.8,brow:-4,tilt:8},arms:[arm(30,15,10),arm(40,200,15)],enter:1.3,hold:3.9,exit:1.6},
  frightened:{label:'يا ساتر!',detail:'رعشة وكفين للحماية وعرق بارد',emotion:'worried',face:{open:1.15,mouth:.52,round:.9,smile:-.5,brow:-12,worry:.65,tilt:-3},arms:[arm(-110,10,0,-1),arm(-110,10,0,-1)],enter:.9,hold:3.5,exit:1.7},
  heartbroken:{label:'قلبي اتكسر',detail:'سحابة ممطرة وقلب مكسور ودموع',emotion:'sadPout',face:{open:.7,mouth:0,smile:-1,brow:-13,tear:1,tilt:7},arms:[arm(-90,15,6,-1),arm(-90,15,6,-1)],enter:1.5,hold:4.7,exit:1.9},
  bored:{label:'زهقااان',detail:'جفون تقيلة وإيد سانداه وتنهيدة',emotion:'bored',face:{open:.38,mouth:0,smile:.03,brow:0,tilt:9},arms:[arm(85,145,10),arm(-60,0,0,-1)],enter:1.4,hold:4.3,exit:1.6},
  triumphant:{label:'عملتها!',detail:'تحضير ونطتين انتصار وإكليل ذهبي',reaction:'victoryHop',face:{open:0,joy:1,mouth:.8,tilt:-3},arms:[arm(-155,-55,-5,-1),arm(-15,145,15)],enter:.9,hold:3.7,exit:1.65},
  inspired:{label:'لقيتها!',detail:'لمبة بتنور وبريق ونظرة اكتشاف',emotion:'determined',face:{open:1.12,mouth:.26,brow:-5,tilt:-5},arms:[arm(-65,180),arm(-130,-25,0,-1)],enter:1.15,hold:3.6,exit:1.6},
  focused:{label:'تركيز خارق',detail:'نظرة حاسمة ومسح ضوئي وطاقة متجمعة',emotion:'determined',face:{open:.82,mouth:0,smile:.12,brow:7,tilt:0},arms:[arm(20,130,20),arm(20,130,20)],enter:1.4,hold:4.2,exit:1.7},
  enchanted:{label:'مسحور',detail:'كرة نور بين كفيه ونجوم بتلف حواليها',emotion:'amazed',face:{open:1.1,mouth:.2,round:.6,tilt:3},arms:[arm(15,145,-8),arm(15,145,-8)],enter:1.5,hold:4.8,exit:1.8},
  whistle:{label:'تصفيرة صايع',detail:'بصة جانبية وكف على الوسط وتصفيرة بشقاوة',emotion:'proud',face:{open:.94,mouth:.25,round:1,smile:.12,brow:-2,tilt:-6},arms:[arm(-12,152,14),arm(-77,225,8)],enter:1.4,hold:4.2,exit:1.8},
  party:{label:'يلا نحتفل!',detail:'رقصة وكونفيتي ملون ونغمات طايرة',reaction:'dance',face:{open:0,joy:1,mouth:.75,tilt:3},arms:[arm(-165,30,0,-1),arm(-165,30,0,-1)],enter:1.1,hold:3.8,exit:1.7},
};
