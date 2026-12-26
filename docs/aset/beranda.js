// Beranda jrg-lang.org: demo galat: salah, terbaca, dibetulkan, empat mesin; banner; patung mesin dan pencarian fungsi; siang jadi malam saat digulir.

// ── demo galat: salah, terbaca, dibetulkan, empat mesin
(function(){
  var f=document.querySelector('.peraga'),q=function(s){return f.querySelector(s)},qa=function(s){return [].slice.call(f.querySelectorAll(s))};
  var idx=q('.indeks'),ketik=q('.ketik'),mesin=qa('.mesin li'),petunjuk=q('.petunjuk');
  var tenang=matchMedia('(prefers-reduced-motion: reduce)'),giliran=0,PERINTAH=ketik.textContent;
  var kursor=document.createElement('span');kursor.className='kursor diam';kursor.setAttribute('aria-hidden','true');
  function akhir(){f.className='peraga selesai';idx.textContent='-1';kursor.remove();ketik.textContent=PERINTAH;mesin.forEach(function(m){m.style.removeProperty('--p');m.className=''});petunjuk.classList.remove('sorotan')}
  async function main(jeda){
    var g=++giliran,batal=function(){if(g!==giliran)throw 0},tidur=function(ms){return new Promise(function(ok){setTimeout(ok,ms)}).then(batal)};
    try{
      // keadaan awal: indeks salah, layar kosong
      f.className='peraga gagal';idx.textContent='3';petunjuk.classList.remove('sorotan');
      qa('.galat .r').forEach(function(r){r.classList.remove('tampil')});
      ketik.textContent='';ketik.after(kursor);kursor.className='kursor diam';
      await tidur(jeda);
      kursor.className='kursor';
      for(var i=1;i<=PERINTAH.length;i++){ketik.textContent=PERINTAH.slice(0,i);await tidur(28+(i%4)*14)}
      await tidur(260);kursor.remove();
      var r=qa('.galat .r');
      r[0].classList.add('tampil');await tidur(90);r[1].classList.add('tampil');await tidur(420);
      f.classList.add('sorot');await tidur(420);
      r[2].classList.add('tampil');await tidur(520);r[3].classList.add('tampil');
      await tidur(1900);petunjuk.classList.add('sorotan');await tidur(1500);
      // perbaikan
      idx.after(kursor);kursor.className='kursor diam';await tidur(650);kursor.className='kursor';
      f.classList.add('sunting');idx.textContent='';await tidur(260);idx.textContent='-';await tidur(170);idx.textContent='-1';
      await tidur(620);kursor.remove();
      // empat mesin, satu jawaban
      mesin.forEach(function(m){m.className='';m.style.setProperty('--p',0)});
      f.className='peraga jalan tunggu';await tidur(380);
      var lama=[1900,1250,900,620],t0=performance.now();
      await new Promise(function(ok,gagal){(function gambar(t){
        if(g!==giliran)return gagal(0);
        var n=0;mesin.forEach(function(m,i){var p=Math.min(1,Math.max(0,(t-t0)/lama[i]));var e=1-Math.pow(1-p,2.2);m.style.setProperty('--p',e);if(p===1){n++;m.classList.add('sampai')}});
        if(n>0)f.classList.remove('tunggu');
        if(n===4)return ok();requestAnimationFrame(gambar)})(t0)});
      batal();await tidur(500);akhir();
    }catch(e){if(e!==0)throw e}
  }
  q('.ulang').onclick=function(){main(250)};
  
  var mulai=false;
  function siap(){
    if(tenang.matches){akhir();return}
    f.className='peraga gagal';idx.textContent='3';ketik.textContent='';
    new IntersectionObserver(function(e,o){if(e[0].isIntersecting&&!mulai){mulai=true;o.disconnect();main(1150)}},{threshold:.45}).observe(f);
  }
  tenang.addEventListener('change',function(){if(tenang.matches){giliran++;akhir()}});
  siap();
})();

// ── banner
(function(){
  var v=document.querySelector('.siang'),k=document.querySelector('.kepala'),p=document.querySelector('.panggung'),tenang=matchMedia('(prefers-reduced-motion: reduce)');
  function atur(){if(tenang.matches)v.pause();else{var j=v.play();if(j)j.catch(function(){})}}
  atur();tenang.addEventListener('change',atur);
  // catatan terakhir, bukan yang pertama: beberapa perubahan bisa datang sekaligus
  new IntersectionObserver(function(e){var ada=e[e.length-1].isIntersecting;k.classList.toggle('lewat',!ada);if(ada)atur();else v.pause()},{rootMargin:'-120px 0px 0px'}).observe(document.querySelector('.adegan'));
})();

// ── patung mesin dan pencarian fungsi
(function(){
  var ID=document.documentElement.lang==='id';
  var tenang=matchMedia('(prefers-reduced-motion: reduce)'),kecil=matchMedia('(max-width:860px)');
  // patung mesin: matahari bergerak sampai keempat bayangan sama
  var v=document.querySelector('.p-video');
  function sumber(){var s=kecil.matches?v.dataset.kecil:v.dataset.besar;if(v.getAttribute('src')!==s)v.src=s}
  // AbortError berarti diganti sumbernya atau dijeda, bukan gagal
  function putar(){sumber();var p=v.play();if(p)p.catch(function(e){if(e.name!=='AbortError')v.remove()})}
  if(tenang.matches)v.remove();
  else{
    // videonya baru diunduh saat hampir terlihat
    new IntersectionObserver(function(e,o){if(!e[0].isIntersecting)return;o.disconnect();v.preload='auto';sumber();kecil.addEventListener('change',function(){if(jauh)sumber();else putar()})},{rootMargin:'0px 0px -60px'}).observe(v);
    var jauh=true;new IntersectionObserver(function(e){e.forEach(function(x){
      if(x.intersectionRatio===0){jauh=true;v.pause();try{v.currentTime=0}catch(_){}}
      else if(x.intersectionRatio>.5&&jauh){jauh=false;putar()}
    })},{threshold:[0,.51]}).observe(document.querySelector('.patung'));}
  // pencarian fungsi
  var F=(window.JRG_FUNGSI||'').split(' '),L=document.querySelector('.lautan'),I=document.getElementById('cari-fn'),O=document.querySelector('.cari-baris output');
  function aman(s){return s.replace(/&/g,'&amp;').replace(/</g,'&lt;')}
  function tulis(){
    var q=I.value.trim().toLowerCase(),r=q?F.filter(function(f){return f.toLowerCase().indexOf(q)>=0}).sort():F;
    L.classList.toggle('saring',!!q);L.scrollTop=0;
    O.textContent=r.length+(ID?' fungsi':r.length===1?' function':' functions');
    L.innerHTML=r.map(function(f){
      if(q){var i=f.toLowerCase().indexOf(q);return '<span>'+aman(f.slice(0,i))+'<mark>'+aman(f.slice(i,i+q.length))+'</mark>'+aman(f.slice(i+q.length))+'</span>'}
      var k=f.indexOf('::');return k>0?'<span><i>'+aman(f.slice(0,k+2))+'</i>'+aman(f.slice(k+2))+'</span>':'<span>'+aman(f)+'</span>'}).join(' ')||'<span>'+(ID?'Tidak ada yang bernama begitu.':'Nothing by that name.')+'</span>';
  }
  I.addEventListener('input',tulis);tulis();
})();

// ── siang jadi malam saat digulir
(function(){
  var r=document.documentElement,kunci=null,s=document.querySelector('.gelap-penuh'),t=document.querySelector('.tutup'),minta=false;
  // pilihan pembaca (kunci yang sama dengan situs.js) menang, lalu setelan sistem; selain itu ikut guliran
  try{kunci=localStorage.getItem('jrg-tema')}catch(e){}
  if(!kunci&&matchMedia('(prefers-color-scheme: dark)').matches)kunci='gelap';
  function hitung(){minta=false;
    var malam=s.getBoundingClientRect().top<innerHeight+60;
    r.dataset.tema=kunci||(malam?'gelap':'terang');
    var a=t.getBoundingClientRect();t.classList.toggle('tiba',a.top<innerHeight*.62);
  }
  function jadwal(){if(!minta){minta=true;requestAnimationFrame(hitung)}}
  addEventListener('scroll',jadwal,{passive:true});addEventListener('resize',jadwal);
  document.querySelector('[data-aksi="tema"]').onclick=function(e){
    e.stopPropagation(); // supaya situs.js tidak ikut membalik temanya
    kunci=r.dataset.tema==='gelap'?'terang':'gelap';try{localStorage.setItem('jrg-tema',kunci)}catch(_){}
    hitung();
  };
  hitung();
})();
