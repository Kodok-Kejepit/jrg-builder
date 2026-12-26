// Panggung halaman profil: matahari berjalan dari satu karya ke karya lain, cahayanya dihitung kartu grafis (WebGL).
// `aset/profil/`: bentuk (suasana, warna, arah) dan 15 lembar cahaya untuk 120 tempat matahari di sepanjang jalurnya.
(function () {
  const CAHAYA = `precision highp float;
varying vec2 q;
uniform sampler2D tS,tA,tN,tn,tE,tF;
uniform vec2 pE,pF,uk;uniform float f,tema;uniform vec3 c,b;
const vec2 LO=vec2(960.,450.),LB=vec2(1920.,1800.);
const float ASP=1920./900.,MAXI=.03;
const vec3 E0=vec3(0.2200000,4.1000000,9.8000000),F0=vec3(0.0000000,-0.3260501,-0.9453525),R0=vec3(1.0000000,-0.0000000,0.0000000),U0=vec3(0.0000000,0.9453525,-0.3260501);
const vec3 PG=vec3(0.8912620,0.8912620,0.8831797),PN=vec3(0.0065850,0.0077510,0.0111261);
float lin(float v){return pow(v,2.2)*MAXI;}
float ambil(vec2 t){return mix(lin(texture2D(tE,(t+.5+pE*LO)/LB).r),lin(texture2D(tF,(t+.5+pF*LO)/LB).r),f);}
vec3 nrm(vec3 g){vec2 n=g.xy*2.-1.;return vec3(n,sqrt(max(0.,1.-dot(n,n))));}
float s5(float t){t=clamp(t,0.,1.);return t*t*t*(t*(6.*t-15.)+10.);}
float s3(float t){t=clamp(t,0.,1.);return t*t*(3.-2.*t);}
void main(){
  vec3 g=texture2D(tN,q).rgb;float o=g.z;vec3 n=nrm(g);
  // penyinaran lantai dan benda diambil terpisah supaya tepinya tetap tajam
  vec2 p=q*LO-.5,i=floor(p),k=p-i;float el=0.,wl=0.,eo=0.,wo=0.;
  for(int y=0;y<2;y++)for(int x=0;x<2;x++){vec2 d=vec2(float(x),float(y)),t=clamp(i+d,vec2(0.),LO-1.);vec2 w2=mix(1.-k,k,d);float w=w2.x*w2.y+.002;
    vec3 h=texture2D(tn,(t+.5)/LO).rgb;float e=ambil(t),a=1.-h.z,m=max(0.,dot(nrm(h),n));a*=a;a*=a;float ob=h.z*h.z;ob*=ob;m*=m;m*=m;m*=m;
    float A=w*(a+1e-4),O=w*(ob+1e-4)*(m+.004);el+=A*e;wl+=A;eo+=O*e;wo+=O;}
  el/=wl;eo/=wo;
  vec3 S=pow(texture2D(tS,q).rgb,vec3(2.2)),alb=pow(texture2D(tA,q).rgb,vec3(2.2));
  // titik lantai di balik piksel ini, dan cahaya tanpa halangan di sana
  vec3 D=normalize(F0*4.4500+R0*((q.x*2.-1.)*ASP)+U0*(1.-q.y*2.));vec3 P=E0+D*(-E0.y/min(D.y,-1e-4)),l=c-P;float d2=dot(l,l),l0=.0256*l.y/(d2*sqrt(d2));
  float T=s5(q.y/.30)*s5((1.-q.y)/.42),T2=s3(q.y/.26)*s3((1.-q.y)/.2);
  vec2 dp=(q-b.xy)*vec2(ASP,1.);float r=b.z,d=length(dp),px=1./uk.y,bola=clamp((r-d)/px+.5,0.,1.),u=clamp(d/r,0.,1.),j=max(d-r,0.);
  float hal=(exp(-j/(r*1.1))*.55+exp(-j/(r*4.5))*.22)*T2,muka=1.-.30*pow(u,2.2);
  vec3 siang=vec3(0.),malam=vec3(0.);
  if(tema>.001){
    float Z=l0*62.,fl=clamp((S.g/0.76830*.46+el*62.)/(.46+Z),0.,1.02),w=clamp(Z/(.46+Z),0.,1.);
    vec3 x=PG*(1.+(fl-1.)*T)*(1.-w*T*vec3(0.,.045,.11))*(1.-o)+(S*vec3(.40,.41,.435)+alb*eo*62.*vec3(1.,.88,.74)*.95)*o;
    vec3 e=.75+.25*(1.-2./(exp(2.*(x-.75)/.25)+1.));x=mix(x,e,step(.75,x));
    x*=1.-hal*vec3(0.,.28,.62);x=mix(x,vec3(1.,.36,.07)*muka,bola);siang=pow(max(x,0.),vec3(1./2.2));
  }
  if(tema<.999){
    vec3 H=vec3(1.,.70,.45),L=(S/0.76830*PN+el*.78*46.*H*.46*T)*T+PN*(1.-T),O=S*PN*4.2+alb*eo*46.*H;
    vec3 x=L*(1.-o)+O*o,e=.6+.4*(1.-2./(exp(2.*(x-.6)/.4)+1.));x=mix(x,e,step(.6,x));
    x+=hal*vec3(1.,.33,.07)*.55;x=mix(x,vec3(1.,.62,.27)*muka,bola);malam=pow(max(x,0.),vec3(1./2.2));
  }
  vec3 x=mix(malam,siang,tema);
  float z=fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))));
  gl_FragColor=vec4(x+(z-.5)/255.,1.);
}`;

  // Jalur matahari (x, y, z) dan tempat tengah gambar di layar sempit, keduanya berjarak rata sepanjang PANJANG.
  const JUMLAH = 120, PANJANG = 9.703008, HENTI = [3.48456, 6.47236, 8.24297, 9.70301];
  const JALUR = [
    -6.3, 0.55, 1.3, -6.26464, 0.56932, 1.29673, -6.22916, 0.58843, 1.29345, -6.19358, 0.60734, 1.29016, -6.15789, 0.62604, 1.28687, -6.12209,
    0.64454, 1.28357, -6.08619, 0.66283, 1.28027, -6.05018, 0.68092, 1.27697, -6.01407, 0.6988, 1.27367, -5.97786, 0.71648, 1.27036, -5.94155,
    0.73395, 1.26706, -5.90515, 0.75122, 1.26376, -5.86865, 0.76829, 1.26046, -5.83205, 0.78515, 1.25716, -5.79536, 0.80182, 1.25387, -5.75858,
    0.81827, 1.25058, -5.72171, 0.83453, 1.2473, -5.68475, 0.85059, 1.24403, -5.64771, 0.86645, 1.24076, -5.61058, 0.88212, 1.23751, -5.57337,
    0.89758, 1.23426, -5.53607, 0.91285, 1.23103, -5.4987, 0.92793, 1.22781, -5.46124, 0.94281, 1.2246, -5.42371, 0.9575, 1.22141, -5.38611, 0.972,
    1.21823, -5.34843, 0.98632, 1.21507, -5.31068, 1.00044, 1.21193, -5.27286, 1.01438, 1.20881, -5.23497, 1.02814, 1.20571, -5.19701, 1.04172,
    1.20263, -5.15899, 1.05512, 1.19958, -5.12091, 1.06834, 1.19654, -5.08276, 1.08138, 1.19354, -5.04455, 1.09426, 1.19056, -5.00628, 1.10696,
    1.1876, -4.96795, 1.11949, 1.18468, -4.92957, 1.13186, 1.18178, -4.89114, 1.14406, 1.17892, -4.85265, 1.15611, 1.17609, -4.81411, 1.16799,
    1.17329, -4.77551, 1.17972, 1.17052, -4.73687, 1.1913, 1.16779, -4.69819, 1.20273, 1.1651, -4.65945, 1.21401, 1.16244, -4.62068, 1.22514,
    1.15983, -4.58186, 1.23613, 1.15725, -4.54299, 1.24699, 1.15471, -4.50409, 1.25771, 1.15222, -4.46515, 1.26829, 1.14977, -4.42617, 1.27875,
    1.14737, -4.38715, 1.28908, 1.14501, -4.3481, 1.29929, 1.1427, -4.30902, 1.30938, 1.14043, -4.2699, 1.31935, 1.13822, -4.23075, 1.32921,
    1.13605, -4.19157, 1.33896, 1.13394, -4.15237, 1.34861, 1.13188, -4.11313, 1.35815, 1.12987, -4.07387, 1.36759, 1.12792, -4.03458, 1.37693,
    1.12603, -3.99527, 1.38619, 1.12419, -3.95593, 1.39535, 1.12241, -3.91657, 1.40443, 1.12069, -3.87719, 1.41343, 1.11903, -3.83779, 1.42235,
    1.11743, -3.79837, 1.4312, 1.11589, -3.75893, 1.43998, 1.11442, -3.71948, 1.44869, 1.11302, -3.68001, 1.45734, 1.11167, -3.64052, 1.46593,
    1.1104, -3.60102, 1.47446, 1.1092, -3.56151, 1.48294, 1.10806, -3.52198, 1.49138, 1.10699, -3.48245, 1.49977, 1.106, -3.4429, 1.50812, 1.10507,
    -3.40335, 1.51643, 1.10423, -3.36378, 1.52472, 1.10345, -3.32421, 1.53297, 1.10275, -3.28463, 1.5412, 1.10213, -3.24505, 1.54941, 1.10158,
    -3.20546, 1.5576, 1.10112, -3.16587, 1.56578, 1.10073, -3.12628, 1.57395, 1.10043, -3.08668, 1.58212, 1.1002, -3.04709, 1.59029, 1.10006,
    -3.00749, 1.59845, 1.1, -2.9679, 1.60663, 1.1, -2.9283, 1.61481, 1.1, -2.88871, 1.62299, 1.1, -2.84912, 1.63117, 1.1, -2.80953, 1.63936, 1.1,
    -2.76993, 1.64753, 1.1, -2.73034, 1.6557, 1.1, -2.69074, 1.66386, 1.1, -2.65114, 1.67201, 1.1, -2.61154, 1.68014, 1.1, -2.57193, 1.68826, 1.1,
    -2.53232, 1.69636, 1.1, -2.49271, 1.70443, 1.1, -2.45309, 1.71248, 1.1, -2.41346, 1.7205, 1.1, -2.37383, 1.72849, 1.1, -2.33419, 1.73645, 1.1,
    -2.29455, 1.74438, 1.1, -2.2549, 1.75227, 1.1, -2.21523, 1.76011, 1.1, -2.17557, 1.76792, 1.1, -2.13589, 1.77568, 1.1, -2.0962, 1.78339, 1.1,
    -2.05651, 1.79105, 1.1, -2.0168, 1.79866, 1.1, -1.97708, 1.80621, 1.1, -1.93735, 1.81371, 1.1, -1.89761, 1.82114, 1.1, -1.85786, 1.82852, 1.1,
    -1.8181, 1.83582, 1.1, -1.77832, 1.84306, 1.1, -1.73853, 1.85022, 1.1, -1.69873, 1.85731, 1.1, -1.65891, 1.86433, 1.1, -1.61908, 1.87126, 1.1,
    -1.57924, 1.87811, 1.1, -1.53938, 1.88488, 1.1, -1.49951, 1.89156, 1.1, -1.45962, 1.89815, 1.1, -1.41971, 1.90465, 1.1, -1.3798, 1.91105, 1.1,
    -1.33986, 1.91735, 1.1, -1.29991, 1.92355, 1.1, -1.25994, 1.92965, 1.1, -1.21996, 1.93564, 1.1, -1.17996, 1.94152, 1.1, -1.13994, 1.94728, 1.1,
    -1.09991, 1.95294, 1.1, -1.05986, 1.95847, 1.1, -1.0198, 1.96388, 1.1, -0.97972, 1.96917, 1.1, -0.93962, 1.97433, 1.1, -0.8995, 1.97936, 1.1,
    -0.85937, 1.98426, 1.1, -0.81922, 1.98903, 1.1, -0.77906, 1.99365, 1.1, -0.73888, 1.99814, 1.1, -0.69869, 2.00248, 1.1, -0.65847, 2.00667, 1.1,
    -0.61825, 2.01071, 1.1, -0.57801, 2.0146, 1.1, -0.53775, 2.01833, 1.1, -0.49748, 2.0219, 1.1, -0.45719, 2.02531, 1.1, -0.41689, 2.02856, 1.1,
    -0.37658, 2.03164, 1.1, -0.33626, 2.03455, 1.1, -0.29592, 2.03728, 1.1, -0.25557, 2.03984, 1.1, -0.21521, 2.04221, 1.1, -0.17484, 2.04441, 1.1,
    -0.13447, 2.04641, 1.1, -0.09408, 2.04823, 1.1, -0.05368, 2.04986, 1.1, -0.01328, 2.0513, 1.1, 0.02713, 2.05254, 1.1, 0.06755, 2.0536, 1.1,
    0.10797, 2.05449, 1.1, 0.14839, 2.05521, 1.1, 0.18882, 2.05576, 1.1, 0.22924, 2.05615, 1.1, 0.26967, 2.0564, 1.1, 0.3101, 2.0565, 1.1, 0.35053,
    2.05647, 1.1, 0.39096, 2.0563, 1.1, 0.43139, 2.05601, 1.1, 0.47181, 2.0556, 1.1, 0.51224, 2.05508, 1.1, 0.55266, 2.05445, 1.1, 0.59309, 2.05373,
    1.1, 0.63351, 2.05291, 1.1, 0.67393, 2.05201, 1.1, 0.71434, 2.05103, 1.1, 0.75476, 2.04998, 1.1, 0.79517, 2.04886, 1.1, 0.83559, 2.04768, 1.1,
    0.876, 2.04645, 1.1, 0.9164, 2.04518, 1.1, 0.95681, 2.04386, 1.1, 0.99722, 2.04251, 1.1, 1.03763, 2.04113, 1.1, 1.07803, 2.03974, 1.1, 1.11843,
    2.03833, 1.1, 1.15884, 2.03691, 1.1, 1.19924, 2.03549, 1.1, 1.23965, 2.03408, 1.1, 1.28005, 2.03267, 1.1, 1.32046, 2.03129, 1.1, 1.36086,
    2.02993, 1.1, 1.40127, 2.02861, 1.1, 1.44168, 2.02732, 1.1, 1.48209, 2.02607, 1.1, 1.5225, 2.02488, 1.1, 1.56292, 2.02375, 1.1, 1.60333,
    2.02267, 1.1, 1.64375, 2.02167, 1.1, 1.68417, 2.02075, 1.1, 1.72459, 2.01991, 1.1, 1.76501, 2.01916, 1.1, 1.80543, 2.01849, 1.1, 1.84586,
    2.0179, 1.1, 1.88628, 2.01739, 1.1, 1.92671, 2.01696, 1.1, 1.96714, 2.0166, 1.1, 2.00757, 2.0163, 1.1, 2.04799, 2.01607, 1.1, 2.08842, 2.01589,
    1.1, 2.12885, 2.01577, 1.1, 2.16928, 2.0157, 1.1, 2.20971, 2.01568, 1.1, 2.25014, 2.01571, 1.1, 2.29057, 2.01577, 1.1, 2.331, 2.01588, 1.1,
    2.37143, 2.01601, 1.1, 2.41186, 2.01618, 1.1, 2.45228, 2.01637, 1.1, 2.49271, 2.01658, 1.1, 2.53314, 2.01681, 1.1, 2.57357, 2.01706, 1.1, 2.614,
    2.01732, 1.1, 2.65443, 2.01758, 1.1, 2.69486, 2.01785, 1.1, 2.73528, 2.01812, 1.1, 2.77571, 2.01838, 1.1, 2.81614, 2.01864, 1.1, 2.85657,
    2.01889, 1.1, 2.897, 2.01912, 1.1, 2.93743, 2.01933, 1.1, 2.97785, 2.01952, 1.1, 3.01828, 2.01968, 1.1, 3.05871, 2.01982, 1.1, 3.09914, 2.01992,
    1.1, 3.13957, 2.01998, 1.1, 3.18, 2.02, 1.1
  ];
  const PUSAT = [
    0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215,
    0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215,
    0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215,
    0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215,
    0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.215, 0.21507, 0.21535, 0.21584, 0.21653, 0.21743, 0.21852, 0.2198, 0.22126, 0.22291, 0.22474,
    0.22674, 0.2289, 0.23124, 0.23373, 0.23638, 0.23918, 0.24212, 0.24521, 0.24843, 0.25179, 0.25528, 0.25889, 0.26262, 0.26647, 0.27043, 0.27449,
    0.27866, 0.28292, 0.28728, 0.29172, 0.29625, 0.30086, 0.30555, 0.3103, 0.31512, 0.32001, 0.32495, 0.32995, 0.33499, 0.34008, 0.34521, 0.35037,
    0.35556, 0.36078, 0.36603, 0.37129, 0.37656, 0.38184, 0.38713, 0.39242, 0.3977, 0.40297, 0.40823, 0.41347, 0.41869, 0.42388, 0.42904, 0.43416,
    0.43924, 0.44428, 0.44927, 0.45421, 0.45909, 0.4639, 0.46865, 0.47333, 0.47793, 0.48245, 0.48689, 0.49124, 0.49549, 0.49965, 0.5037, 0.50765,
    0.51152, 0.51538, 0.51923, 0.52307, 0.5269, 0.53072, 0.53452, 0.53832, 0.54211, 0.54589, 0.54967, 0.55344, 0.55721, 0.56097, 0.56473, 0.56848,
    0.57223, 0.57599, 0.57974, 0.58349, 0.58724, 0.59099, 0.59475, 0.59851, 0.60227, 0.60603, 0.60981, 0.61358, 0.61737, 0.62116, 0.62496, 0.62877,
    0.63259, 0.63642, 0.64026, 0.64411, 0.64798, 0.65186, 0.65575, 0.65966, 0.66358, 0.66752, 0.67148, 0.67545, 0.67944, 0.68344, 0.68745, 0.69147,
    0.6955, 0.69953, 0.70358, 0.70764, 0.71171, 0.71579, 0.71988, 0.72398, 0.72809, 0.7322, 0.73633, 0.74047, 0.74461, 0.74876, 0.75293, 0.7571,
    0.76128, 0.76547, 0.76967, 0.77388, 0.77809, 0.78232, 0.78655, 0.79079, 0.79504, 0.79929, 0.80356, 0.80783, 0.81211, 0.8164, 0.8207, 0.825
  ];
  const RASIO = 1920 / 900;
  const KAMERA = { E: [0.22, 4.1, 9.8], F: [0, -0.3260501400947801, -0.9453524771978832], R: [1, 0, 0], U: [0, 0.9453524771978832, -0.3260501400947801], fokus: 4.45 };

  const akar = document.documentElement;
  const lapis = document.querySelector('.lapis'), kanvas = lapis.querySelector('canvas');
  const tombol = Array.from(document.querySelectorAll('.pilih button')), cerita = Array.from(document.querySelectorAll('.cerita article'));
  const bahan = Array.from(lapis.querySelector('template').content.querySelectorAll('img'), function (g) { return g.getAttribute('src'); });
  const tenang = matchMedia('(prefers-reduced-motion: reduce)'), sempit = matchMedia('(max-width: 860px)');
  let kini = 0, siap = false;

  // ── gerak: kurva pangkat lima, jadi kecepatannya tetap tersambung walau tujuannya diganti di tengah jalan ──
  const g = { c: [0, 0, 0, 0, 0, 0], T: 0, t0: 0, ke: 0, jalan: false };
  function nilai(t) {
    const c = g.c;
    if (t >= g.T) return [g.ke, 0, 0];
    return [c[0] + t * (c[1] + t * (c[2] + t * (c[3] + t * (c[4] + t * c[5])))),
      c[1] + t * (2 * c[2] + t * (3 * c[3] + t * (4 * c[4] + t * 5 * c[5]))),
      2 * c[2] + t * (6 * c[3] + t * (12 * c[4] + t * 20 * c[5]))];
  }
  function tuju(x, lama) {
    const kiniMs = performance.now(), n = g.jalan ? nilai((kiniMs - g.t0) / 1000) : [g.ke, 0, 0];
    const p = n[0], v = n[1], a = n[2], d = x - p, T = tenang.matches ? .001 : lama || Math.min(2.3, 1.05 + Math.abs(d) * .17);
    const T2 = T * T, T3 = T2 * T;
    g.c = [p, v, a / 2, (20 * d - 12 * v * T - 3 * a * T2) / (2 * T3), (-30 * d + 16 * v * T + 3 * a * T2) / (2 * T3 * T), (12 * d - 6 * v * T - a * T2) / (2 * T3 * T2)];
    g.T = T; g.t0 = kiniMs; g.ke = x; g.jalan = true;
    bangun();
  }
  function baca(L, s, k) {
    const n = L.length / k - 1, q = Math.max(0, Math.min(1, s / PANJANG)) * n, i = Math.min(n - 1, Math.floor(q)), f = q - i, o = [];
    for (let j = 0; j < k; j++) o.push(L[i * k + j] * (1 - f) + L[(i + 1) * k + j] * f);
    return o;
  }

  // ── kartu grafis ──
  const gl = kanvas.getContext('webgl', { alpha: false, antialias: false, depth: false, powerPreference: 'high-performance' });
  let U = {}, lembar = [];
  function bayang(jenis, sumber) {
    const o = gl.createShader(jenis);
    gl.shaderSource(o, sumber); gl.compileShader(o);
    if (!gl.getShaderParameter(o, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(o) || 'shader');
    return o;
  }
  function tekstur(gambar, abu, halus) {
    const t = gl.createTexture(), f = abu ? gl.LUMINANCE : gl.RGB, q = halus ? gl.LINEAR : gl.NEAREST;
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, f, f, gl.UNSIGNED_BYTE, gambar);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, q);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, q);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return t;
  }
  function susunProgram() {
    const p = gl.createProgram();
    gl.attachShader(p, bayang(gl.VERTEX_SHADER, 'attribute vec2 a;varying vec2 q;void main(){q=vec2(a.x*.5+.5,.5-a.y*.5);gl_Position=vec4(a,0.,1.);}'));
    gl.attachShader(p, bayang(gl.FRAGMENT_SHADER, CAHAYA));
    gl.linkProgram(p); gl.useProgram(p);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(p, 'a');
    gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    U = {};
    ['tS', 'tA', 'tN', 'tn', 'tE', 'tF', 'pE', 'pF', 'f', 'c', 'b', 'tema', 'uk'].forEach(function (n) { U[n] = gl.getUniformLocation(p, n); });
    ['tS', 'tA', 'tN', 'tn', 'tE', 'tF'].forEach(function (n, i) { gl.uniform1i(U[n], i); });
  }

  // Perangkat lambat: ketajamannya yang turun sedikit demi sedikit, bukan jumlah gambar per detiknya.
  let hidup = 0, temaSampai = 0, mutu = 1, lalu = 0, berat = 0, hitung = 0;
  function jaga(now) {
    const d = now - lalu;
    lalu = now;
    if (d <= 0 || d > 400 || now - d < 1) return;
    berat += d;
    if (++hitung < 8) return;
    if (berat / hitung > 21 && mutu > .5) mutu = Math.max(.5, mutu * .8);
    berat = hitung = 0;
  }
  function ukuran(penuh) {
    const d = Math.min(devicePixelRatio || 1, sempit.matches ? 2.5 : 2);
    const w = Math.round(Math.min(1920, Math.max(1366, lapis.clientWidth * d)) * (penuh ? 1 : mutu)), h = Math.round(w / RASIO);
    if (kanvas.width !== w || kanvas.height !== h) { kanvas.width = w; kanvas.height = h; }
  }
  function proyeksi(p) {
    const e = KAMERA.E, x = p[0] - e[0], y = p[1] - e[1], z = p[2] - e[2];
    const d = function (v) { return x * v[0] + y * v[1] + z * v[2]; }, k = d(KAMERA.F);
    return [(d(KAMERA.R) / k * KAMERA.fokus / RASIO + 1) / 2, (1 - d(KAMERA.U) / k * KAMERA.fokus) / 2, .16 / k * KAMERA.fokus / 2];
  }
  function gambar(s, tema) {
    const q = Math.max(0, Math.min(JUMLAH - 1.0001, s / PANJANG * (JUMLAH - 1))), i = Math.floor(q), j = i + 1, p = baca(JALUR, s, 3);
    const petak = function (k) { k %= 8; return [k % 2, k >> 1]; };
    gl.activeTexture(gl.TEXTURE4); gl.bindTexture(gl.TEXTURE_2D, lembar[i >> 3]);
    gl.activeTexture(gl.TEXTURE5); gl.bindTexture(gl.TEXTURE_2D, lembar[j >> 3]);
    gl.viewport(0, 0, kanvas.width, kanvas.height);
    gl.uniform2fv(U.pE, petak(i)); gl.uniform2fv(U.pF, petak(j)); gl.uniform1f(U.f, q - i);
    gl.uniform3fv(U.c, p); gl.uniform3fv(U.b, proyeksi(p));
    gl.uniform1f(U.tema, tema); gl.uniform2f(U.uk, kanvas.width, kanvas.height);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  // Di layar sempit gambarnya lebih lebar dari layar dan ikut bergeser bersama mataharinya.
  function geser(s) {
    if (!sempit.matches) { lapis.style.transform = ''; return; }
    const W = lapis.offsetWidth, w = innerWidth, m = W - w, k = w * .12;
    let a = Math.max(0, baca(PUSAT, s, 1)[0] * W - w / 2);
    if (a > m - k) a = m - k + k * (1 - Math.exp(-(a - (m - k)) / k));
    lapis.style.transform = 'translate3d(' + (-a) + 'px,0,0)';
  }
  // Dibaca dari warna latar halaman yang sedang beralih, jadi siang dan malamnya selalu serempak.
  function terang() {
    const m = getComputedStyle(document.body).backgroundColor.match(/[\d.]+/g);
    return m ? Math.max(0, Math.min(1, (m[0] - 26) / 216)) : 0;
  }
  function bangun() { if (!hidup && siap) hidup = requestAnimationFrame(bingkai); }
  function bingkai(now) {
    hidup = 0;
    if (!siap) return;
    jaga(now);
    const t = (now - g.t0) / 1000, s = g.jalan ? nilai(Math.max(0, t))[0] : g.ke;
    if (g.jalan && t >= g.T) g.jalan = false;
    // Terus menggambar sampai siang atau malamnya sampai, berapa pun lambatnya; batasnya untuk warna latar paksaan sistem.
    const tema = terang(), sampai = akar.dataset.tema === 'gelap' ? 0 : 1;
    const terus = g.jalan || (tema !== sampai && now < temaSampai);
    ukuran(!terus); geser(s); gambar(s, tema);
    if (terus) bangun(); else lalu = 0;
  }

  // ── memilih karya ──
  let tunda = 0;
  function pilih(i, fokus) {
    if (fokus) tombol[i].focus();
    if (i === kini) return;
    kini = i;
    tombol.forEach(function (b, k) {
      b.setAttribute('aria-selected', k === i);
      b.tabIndex = k === i ? 0 : -1;
      cerita[k].classList.toggle('ada', k === i);
    });
    if (siap) tuju(HENTI[i]); else geser(HENTI[i]);
  }
  tombol.forEach(function (b, i) {
    b.addEventListener('click', function () { clearTimeout(tunda); pilih(i); });
    b.addEventListener('pointerenter', function (e) {
      if (e.pointerType !== 'mouse') return;
      clearTimeout(tunda);
      tunda = setTimeout(function () { pilih(i); }, 110);
    });
    b.addEventListener('pointerleave', function () { clearTimeout(tunda); });
    b.addEventListener('keydown', function (e) {
      const n = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
      if (n) { e.preventDefault(); pilih((kini + n + 4) % 4, true); }
    });
  });
  let sentuh = null;
  lapis.addEventListener('pointerdown', function (e) { sentuh = [e.clientX, e.clientY]; });
  addEventListener('pointercancel', function () { sentuh = null; });
  addEventListener('pointerup', function (e) {
    if (!sentuh) return;
    const d = e.clientX - sentuh[0], tegak = Math.abs(e.clientY - sentuh[1]);
    if (sempit.matches && Math.abs(d) > 36 && Math.abs(d) > tegak) pilih(Math.max(0, Math.min(3, kini + (d < 0 ? 1 : -1))));
    sentuh = null;
  });
  addEventListener('resize', function () { if (siap) bangun(); else geser(HENTI[kini]); });
  new MutationObserver(function () { temaSampai = performance.now() + 10000; bangun(); }).observe(akar, { attributeFilter: ['data-tema'] });

  // ── memuat ──
  function cadangan() { lapis.classList.add('tanpa-gl'); geser(HENTI[kini]); }
  async function mulai() {
    // Jaringan lambat: gambar diam dulu, lalu kanvasnya menyusul di tempat yang sama tanpa matahari terbit.
    const telat = setTimeout(cadangan, 1500);
    try {
      susunProgram();
      const berkas = bahan.map(function (src) { const g = new Image(); g.src = src; return g; });
      lembar = [];
      // Dibuka satu per satu: 19 gambar terbuka bersamaan memakan ±250 MB di HP.
      for (let k = 0; k < berkas.length; k++) {
        await berkas[k].decode();
        gl.activeTexture(gl.TEXTURE0 + Math.min(k, 4));
        const t = tekstur(berkas[k], k > 3, k !== 3);
        if (k > 3) lembar.push(t);
        berkas[k] = null;
      }
      if (gl.isContextLost()) return;
    } catch (e) {
      cadangan();
      return;
    } finally {
      clearTimeout(telat);
    }
    const diam = tenang.matches || lapis.classList.contains('tanpa-gl');
    siap = true;
    g.jalan = false;
    g.ke = diam ? HENTI[kini] : 0;
    ukuran(true); geser(HENTI[diam ? kini : 0]); gambar(g.ke, terang());
    kanvas.classList.add('nyala');
    temaSampai = performance.now() + 10000;
    bangun();
    if (diam) setTimeout(function () { if (siap) lapis.classList.remove('tanpa-gl'); }, 700);
    else setTimeout(function () { tuju(HENTI[kini], 2.2); }, 350);
  }
  if (!gl) { cadangan(); return; }
  // HP sering mengambil kembali kartu grafisnya dari tab yang ditinggal.
  kanvas.addEventListener('webglcontextlost', function (e) { e.preventDefault(); siap = false; kanvas.classList.remove('nyala'); cadangan(); });
  kanvas.addEventListener('webglcontextrestored', mulai);
  mulai();
})();
