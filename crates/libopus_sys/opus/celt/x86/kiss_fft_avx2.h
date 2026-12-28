/* The butterflies of kiss_fft.c, four complex values at a time. For a build in
   which the compiler may use AVX2 and FMA everywhere. They take the same steps
   as the scalar ones, so results differ by rounding only. All stages but the
   first have an m that is a multiple of 4, as kiss_fft.c already relies on. */

#ifndef KISS_FFT_AVX2_H
#define KISS_FFT_AVX2_H

#include <immintrin.h>

static OPUS_INLINE __m256 load4(const kiss_fft_cpx *p) { return _mm256_loadu_ps(&p->r); }
static OPUS_INLINE void store4(kiss_fft_cpx *p, __m256 v) { _mm256_storeu_ps(&p->r, v); }

/* Every stride-th twiddle. */
static OPUS_INLINE __m256 twiddles4(const kiss_twiddle_cpx *t, size_t stride)
{
   __m128 lo, hi;
   if (stride == 1) return _mm256_loadu_ps(&t->r);
   lo = _mm_loadh_pi(_mm_castsi128_ps(_mm_loadl_epi64((const __m128i*)(const void*)t)),
         (const __m64*)(const void*)(t+stride));
   hi = _mm_loadh_pi(_mm_castsi128_ps(_mm_loadl_epi64((const __m128i*)(const void*)(t+2*stride))),
         (const __m64*)(const void*)(t+3*stride));
   return _mm256_insertf128_ps(_mm256_castps128_ps256(lo), hi, 1);
}

static OPUS_INLINE __m256 swap_ri(__m256 a) { return _mm256_permute_ps(a, 0xb1); }

static OPUS_INLINE __m256 cmul4(__m256 a, __m256 t)
{
   return _mm256_fmaddsub_ps(a, _mm256_moveldup_ps(t),
         _mm256_mul_ps(swap_ri(a), _mm256_movehdup_ps(t)));
}

/* a - i*b and a + i*b */
static OPUS_INLINE __m256 sub_i(__m256 a, __m256 b)
{
   const __m256 odd = _mm256_castsi256_ps(_mm256_set1_epi64x((long long)0x8000000000000000ULL));
   return _mm256_add_ps(a, _mm256_xor_ps(swap_ri(b), odd));
}
static OPUS_INLINE __m256 add_i(__m256 a, __m256 b)
{
   return _mm256_addsub_ps(a, swap_ri(b));
}

static void kf_bfly2_avx2(kiss_fft_cpx *Fout, int N)
{
   int i;
   const float h = 0.7071067812f;
   const __m256 tw = _mm256_setr_ps(1, 0, h, -h, 0, -1, -h, -h);
   for (i=0;i<N;i++)
   {
      __m256 a = load4(Fout), b = cmul4(load4(Fout+4), tw);
      store4(Fout, _mm256_add_ps(a, b));
      store4(Fout+4, _mm256_sub_ps(a, b));
      Fout += 8;
   }
}

/* Each four values are one transform, whose twiddles are all 1. */
static void kf_bfly4_first_avx2(kiss_fft_cpx *Fout, int N)
{
   int i;
   const __m256 minus = _mm256_setr_ps(0.f, 0.f, 0.f, -0.f, 0.f, 0.f, 0.f, -0.f);
   for (i=0;i+1<N;i+=2)
   {
      __m256 v0 = load4(Fout), v1 = load4(Fout+4);
      __m256 ab = _mm256_permute2f128_ps(v0, v1, 0x20);
      __m256 cd = _mm256_permute2f128_ps(v0, v1, 0x31);
      __m256 sum = _mm256_add_ps(ab, cd), dif = _mm256_sub_ps(ab, cd);
      /* [a+c, a-c] and [b+d, -i*(b-d)] */
      __m256 even = _mm256_shuffle_ps(sum, dif, _MM_SHUFFLE(1, 0, 1, 0));
      __m256 odd = _mm256_xor_ps(_mm256_shuffle_ps(sum, dif, _MM_SHUFFLE(2, 3, 3, 2)), minus);
      __m256 p = _mm256_add_ps(even, odd), q = _mm256_sub_ps(even, odd);
      store4(Fout, _mm256_permute2f128_ps(p, q, 0x20));
      store4(Fout+4, _mm256_permute2f128_ps(p, q, 0x31));
      Fout += 8;
   }
   if (i<N)
   {
      __m256 v = load4(Fout);
      __m256 ab = _mm256_permute2f128_ps(v, v, 0x00);
      __m256 cd = _mm256_permute2f128_ps(v, v, 0x11);
      __m256 sum = _mm256_add_ps(ab, cd), dif = _mm256_sub_ps(ab, cd);
      __m256 even = _mm256_shuffle_ps(sum, dif, _MM_SHUFFLE(1, 0, 1, 0));
      __m256 odd = _mm256_xor_ps(_mm256_shuffle_ps(sum, dif, _MM_SHUFFLE(2, 3, 3, 2)), minus);
      store4(Fout, _mm256_permute2f128_ps(_mm256_add_ps(even, odd), _mm256_sub_ps(even, odd), 0x20));
   }
}

static void kf_bfly4_avx2(kiss_fft_cpx *Fout_beg, size_t fstride,
      const kiss_fft_state *st, int m, int N, int mm)
{
   int i, j;
   for (j=0;j<m;j+=4)
   {
      const __m256 tw1 = twiddles4(st->twiddles+j*fstride, fstride);
      const __m256 tw2 = twiddles4(st->twiddles+j*fstride*2, fstride*2);
      const __m256 tw3 = twiddles4(st->twiddles+j*fstride*3, fstride*3);
      kiss_fft_cpx *Fout = Fout_beg+j;
      for (i=0;i<N;i++)
      {
         __m256 a = load4(Fout);
         __m256 b = cmul4(load4(Fout+m), tw1);
         __m256 c = cmul4(load4(Fout+2*m), tw2);
         __m256 d = cmul4(load4(Fout+3*m), tw3);
         __m256 s5 = _mm256_sub_ps(a, c), s0 = _mm256_add_ps(a, c);
         __m256 s3 = _mm256_add_ps(b, d), s4 = _mm256_sub_ps(b, d);
         store4(Fout, _mm256_add_ps(s0, s3));
         store4(Fout+m, sub_i(s5, s4));
         store4(Fout+2*m, _mm256_sub_ps(s0, s3));
         store4(Fout+3*m, add_i(s5, s4));
         Fout += mm;
      }
   }
}

static void kf_bfly3_avx2(kiss_fft_cpx *Fout_beg, size_t fstride,
      const kiss_fft_state *st, int m, int N, int mm)
{
   int i, j;
   const __m256 half = _mm256_set1_ps(.5f);
   const __m256 e = _mm256_set1_ps(st->twiddles[fstride*m].i);
   for (j=0;j<m;j+=4)
   {
      const __m256 tw1 = twiddles4(st->twiddles+j*fstride, fstride);
      const __m256 tw2 = twiddles4(st->twiddles+j*fstride*2, fstride*2);
      kiss_fft_cpx *Fout = Fout_beg+j;
      for (i=0;i<N;i++)
      {
         __m256 a = load4(Fout);
         __m256 b = cmul4(load4(Fout+m), tw1);
         __m256 c = cmul4(load4(Fout+2*m), tw2);
         __m256 s3 = _mm256_add_ps(b, c);
         __m256 s0 = _mm256_mul_ps(_mm256_sub_ps(b, c), e);
         __m256 mid = _mm256_fnmadd_ps(s3, half, a);
         store4(Fout, _mm256_add_ps(a, s3));
         store4(Fout+m, add_i(mid, s0));
         store4(Fout+2*m, sub_i(mid, s0));
         Fout += mm;
      }
   }
}

static void kf_bfly5_avx2(kiss_fft_cpx *Fout_beg, size_t fstride,
      const kiss_fft_state *st, int m, int N, int mm)
{
   int i, u;
   const kiss_twiddle_cpx ya = st->twiddles[fstride*m], yb = st->twiddles[fstride*2*m];
   const __m256 yar = _mm256_set1_ps(ya.r), yai = _mm256_set1_ps(ya.i);
   const __m256 ybr = _mm256_set1_ps(yb.r), ybi = _mm256_set1_ps(yb.i);
   for (u=0;u<m;u+=4)
   {
      const __m256 tw1 = twiddles4(st->twiddles+u*fstride, fstride);
      const __m256 tw2 = twiddles4(st->twiddles+u*fstride*2, fstride*2);
      const __m256 tw3 = twiddles4(st->twiddles+u*fstride*3, fstride*3);
      const __m256 tw4 = twiddles4(st->twiddles+u*fstride*4, fstride*4);
      kiss_fft_cpx *Fout = Fout_beg+u;
      for (i=0;i<N;i++)
      {
         __m256 a = load4(Fout);
         __m256 b = cmul4(load4(Fout+m), tw1);
         __m256 c = cmul4(load4(Fout+2*m), tw2);
         __m256 d = cmul4(load4(Fout+3*m), tw3);
         __m256 e = cmul4(load4(Fout+4*m), tw4);
         __m256 s7 = _mm256_add_ps(b, e), s10 = _mm256_sub_ps(b, e);
         __m256 s8 = _mm256_add_ps(c, d), s9 = _mm256_sub_ps(c, d);
         __m256 s5 = _mm256_add_ps(a, _mm256_fmadd_ps(s7, yar, _mm256_mul_ps(s8, ybr)));
         __m256 s6 = _mm256_fmadd_ps(s10, yai, _mm256_mul_ps(s9, ybi));
         __m256 s11 = _mm256_add_ps(a, _mm256_fmadd_ps(s7, ybr, _mm256_mul_ps(s8, yar)));
         __m256 s12 = _mm256_fmsub_ps(s9, yai, _mm256_mul_ps(s10, ybi));
         store4(Fout, _mm256_add_ps(a, _mm256_add_ps(s7, s8)));
         store4(Fout+m, add_i(s5, s6));
         store4(Fout+4*m, sub_i(s5, s6));
         store4(Fout+2*m, sub_i(s11, s12));
         store4(Fout+3*m, add_i(s11, s12));
         Fout += mm;
      }
   }
}

#endif
