/* Copyright (c) 2007-2008 CSIRO
   Copyright (c) 2007-2009 Xiph.Org Foundation
   Copyright (c) 2007-2016 Jean-Marc Valin */
/*
   Redistribution and use in source and binary forms, with or without
   modification, are permitted provided that the following conditions
   are met:

   - Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.

   - Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.

   THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
   ``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
   LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
   A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER
   OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
   EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
   PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
   PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
   LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
   NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
   SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
*/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include <xmmintrin.h>
#include <emmintrin.h>
#include "celt_lpc.h"
#include "stack_alloc.h"
#include "mathops.h"
#include "vq.h"
#include "x86cpu.h"


#ifndef FIXED_POINT

#if defined(__AVX2__) && defined(__FMA__)
#include <immintrin.h>

/* The search for a band that is not longer than V vectors, as nearly all of them
   are. Nothing is written to memory before the last pulse has its place: for each
   the processor would wait until the one before it can be read back. */
static OPUS_INLINE opus_val16 search_in_registers(const celt_norm *_X, int *iy, int K, int N, const int V)
{
   static const int ones[16] = {-1, -1, -1, -1, -1, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0};
   const __m256 signmask = _mm256_set1_ps(-0.f);
   const __m256 low = _mm256_castsi256_ps(_mm256_set1_epi32(0xff));
   const __m256i firsts = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
   const __m256i eights = _mm256_set1_epi32(8);
   const __m256 one = _mm256_set1_ps(1.f);
   const __m256 two = _mm256_set1_ps(2.f);
   /* The last vector has what is left of the band. */
   const __m256i some = _mm256_loadu_si256((const __m256i*)(const void*)&ones[8*V-N]);
   /* y is twice the number of pulses. */
   __m256 X[3], signs[3], y[3], xy, yy, sums;
   int i, v, pulsesLeft = K;

   sums = _mm256_setzero_ps();
   for (v=0;v<V;v++)
   {
      __m256 x8 = v<V-1 ? _mm256_loadu_ps(&_X[8*v]) : _mm256_maskload_ps(&_X[8*v], some);
      signs[v] = x8;
      X[v] = _mm256_andnot_ps(signmask, x8);
      sums = _mm256_add_ps(sums, X[v]);
      y[v] = _mm256_setzero_ps();
   }
   xy = yy = _mm256_setzero_ps();

   /* Do a pre-search by projecting on the pyramid */
   if (K > (N>>1))
   {
      __m256i pulses = _mm256_setzero_si256();
      __m256 rcp;
      __m128i p4;
      float sum;
      __m128 s4 = _mm_add_ps(_mm256_castps256_ps128(sums), _mm256_extractf128_ps(sums, 1));
      s4 = _mm_add_ps(s4, _mm_movehl_ps(s4, s4));
      s4 = _mm_add_ss(s4, _mm_shuffle_ps(s4, s4, 0x55));
      sum = _mm_cvtss_f32(s4);
      /* If X is too small, just replace it with a pulse at 0 */
      /* Prevents infinities and NaNs from causing too many pulses
         to be allocated. 64 is an approximation of infinity here. */
      if (!(sum > EPSILON && sum < 64))
      {
         X[0] = _mm256_setr_ps(QCONST16(1.f,14), 0, 0, 0, 0, 0, 0, 0);
         for (v=1;v<V;v++) X[v] = _mm256_setzero_ps();
         sum = 1.f;
      }
      /* Using K+e with e < 1 guarantees we cannot get more than K pulses. */
      rcp = _mm256_set1_ps((float)(K+.8)/sum);
      for (v=0;v<V;v++)
      {
         __m256i i8 = _mm256_cvttps_epi32(_mm256_mul_ps(X[v], rcp));
         __m256 y8 = _mm256_cvtepi32_ps(i8);
         pulses = _mm256_add_epi32(pulses, i8);
         xy = _mm256_fmadd_ps(X[v], y8, xy);
         yy = _mm256_fmadd_ps(y8, y8, yy);
         y[v] = _mm256_add_ps(y8, y8);
      }
      p4 = _mm_add_epi32(_mm256_castsi256_si128(pulses), _mm256_extracti128_si256(pulses, 1));
      p4 = _mm_add_epi32(p4, _mm_shuffle_epi32(p4, _MM_SHUFFLE(1, 0, 3, 2)));
      p4 = _mm_add_epi32(p4, _mm_shuffle_epi32(p4, _MM_SHUFFLE(2, 3, 0, 1)));
      pulsesLeft -= _mm_cvtsi128_si32(p4);
      /* [xy, yy, xy, yy] */
      xy = _mm256_hadd_ps(xy, yy);
      s4 = _mm_add_ps(_mm256_castps256_ps128(xy), _mm256_extractf128_ps(xy, 1));
      s4 = _mm_hadd_ps(s4, s4);
      xy = _mm256_broadcastss_ps(s4);
      yy = _mm256_broadcastss_ps(_mm_movehdup_ps(s4));
   }
   /* No pulse is ever best after the end of the band. */
   X[V-1] = _mm256_blendv_ps(_mm256_set1_ps(-100.f), X[V-1], _mm256_castsi256_ps(some));
   y[V-1] = _mm256_blendv_ps(_mm256_set1_ps(100.f), y[V-1], _mm256_castsi256_ps(some));
   celt_sig_assert(pulsesLeft>=0);

   /* This should never happen, but just in case it does (e.g. on silence)
      we fill the first bin with pulses. */
   if (pulsesLeft > N+3)
   {
      __m256 left = _mm256_set1_ps((float)pulsesLeft);
      yy = _mm256_fmadd_ps(left, left, yy);
      yy = _mm256_fmadd_ps(left, _mm256_broadcastss_ps(_mm256_castps256_ps128(y[0])), yy);
      y[0] = _mm256_add_ps(y[0], _mm256_setr_ps(2.f*pulsesLeft, 0, 0, 0, 0, 0, 0, 0));
      pulsesLeft = 0;
   }

   for (i=0;i<pulsesLeft;i++)
   {
      __m256i r[3], most, count = firsts;
      __m256 x_best = _mm256_setzero_ps(), y_best = _mm256_setzero_ps();
      /* The squared magnitude term gets added anyway, so we might as well
         add it outside the loop */
      yy = _mm256_add_ps(yy, one);
      for (v=0;v<V;v++)
      {
         __m256 r8 = _mm256_mul_ps(_mm256_add_ps(X[v], xy), _mm256_rsqrt_ps(_mm256_add_ps(y[v], yy)));
         /* Positive numbers have the order of their bits. The lowest eight mean
            nothing after an estimate that is good for twelve, so the position
            takes their place and comes along with the largest value. */
         r[v] = _mm256_or_si256(count, _mm256_castps_si256(_mm256_andnot_ps(low, r8)));
         most = v ? _mm256_max_epi32(most, r[v]) : r[v];
         count = _mm256_add_epi32(count, eights);
      }
      most = _mm256_max_epi32(most, _mm256_permute2x128_si256(most, most, 1));
      most = _mm256_max_epi32(most, _mm256_shuffle_epi32(most, _MM_SHUFFLE(1, 0, 3, 2)));
      most = _mm256_max_epi32(most, _mm256_shuffle_epi32(most, _MM_SHUFFLE(2, 3, 0, 1)));
      for (v=0;v<V;v++)
      {
         /* No two values are the same, because no two positions are. */
         __m256 best = _mm256_castsi256_ps(_mm256_cmpeq_epi32(r[v], most));
         if (V>1)
         {
            x_best = _mm256_or_ps(x_best, _mm256_and_ps(best, X[v]));
            y_best = _mm256_or_ps(y_best, _mm256_and_ps(best, y[v]));
         } else {
            x_best = X[v];
            y_best = y[v];
         }
         /* y is doubled so we don't have to do it everywhere else */
         y[v] = _mm256_add_ps(y[v], _mm256_and_ps(best, two));
      }
      /* The lowest three bits are the place in the vector. */
      xy = _mm256_add_ps(xy, _mm256_permutevar8x32_ps(x_best, most));
      yy = _mm256_add_ps(yy, _mm256_permutevar8x32_ps(y_best, most));
   }

   /* Put the original sign back. There is room for three more than N. */
   for (v=0;v<V;v++)
   {
      __m256i s8 = _mm256_srai_epi32(_mm256_castps_si256(signs[v]), 31);
      __m256i i8 = _mm256_srli_epi32(_mm256_cvttps_epi32(y[v]), 1);
      i8 = _mm256_xor_si256(_mm256_add_epi32(i8, s8), s8);
      if (N-8*v >= 8)
         _mm256_storeu_si256((__m256i*)(void*)&iy[8*v], i8);
      else {
         _mm_storeu_si128((__m128i*)(void*)&iy[8*v], _mm256_castsi256_si128(i8));
         if (N-8*v > 4)
            _mm_storeu_si128((__m128i*)(void*)&iy[8*v+4], _mm256_extracti128_si256(i8, 1));
      }
   }
   return _mm256_cvtss_f32(yy);
}

/* The search below with eight positions at a time. */
opus_val16 op_pvq_search_sse2(celt_norm *_X, int *iy, int K, int N, int arch)
{
   int i, j;
   int pulsesLeft;
   float xy, yy, sum;
   VARDECL(celt_norm, y);
   VARDECL(celt_norm, X);
   VARDECL(int, iy8);
   const __m256 signmask = _mm256_set1_ps(-0.f);
   const __m256i eights = _mm256_set1_epi32(8);
   const __m256i low = _mm256_set1_epi32(0xff);
   const __m256i firsts = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
   __m256 sums;
   SAVE_STACK;

   (void)arch;
   if (N<=8)
      return search_in_registers(_X, iy, K, N, 1);
   if (N<=16)
      return search_in_registers(_X, iy, K, N, 2);
   if (N<=24)
      return search_in_registers(_X, iy, K, N, 3);
   /* A position has eight bits. No band of any mode is as long. */
   celt_assert(N<=248);
   ALLOC(y, N+7, celt_norm);
   ALLOC(X, N+7, celt_norm);
   ALLOC(iy8, N+7, int);

   OPUS_COPY(X, _X, N);
   for (j=N;j<N+7;j++) X[j] = 0;
   sums = _mm256_setzero_ps();
   for (j=0;j<N;j+=8)
   {
      __m256 x8 = _mm256_andnot_ps(signmask, _mm256_loadu_ps(&X[j]));
      sums = _mm256_add_ps(sums, x8);
      _mm256_storeu_ps(&X[j], x8);
      _mm256_storeu_ps(&y[j], _mm256_setzero_ps());
      _mm256_storeu_si256((__m256i*)(void*)&iy8[j], _mm256_setzero_si256());
   }
   xy = yy = 0;
   pulsesLeft = K;

   /* Do a pre-search by projecting on the pyramid */
   if (K > (N>>1))
   {
      __m256i pulses = _mm256_setzero_si256();
      __m256 yy8 = _mm256_setzero_ps(), xy8 = _mm256_setzero_ps(), rcp;
      __m128i p4;
      __m128 s4 = _mm_add_ps(_mm256_castps256_ps128(sums), _mm256_extractf128_ps(sums, 1));
      s4 = _mm_add_ps(s4, _mm_movehl_ps(s4, s4));
      s4 = _mm_add_ss(s4, _mm_shuffle_ps(s4, s4, 0x55));
      sum = _mm_cvtss_f32(s4);
      /* If X is too small, just replace it with a pulse at 0 */
      /* Prevents infinities and NaNs from causing too many pulses
         to be allocated. 64 is an approximation of infinity here. */
      if (!(sum > EPSILON && sum < 64))
      {
         X[0] = QCONST16(1.f,14);
         for (j=1;j<N;j++) X[j] = 0;
         sum = 1.f;
      }
      /* Using K+e with e < 1 guarantees we cannot get more than K pulses. */
      rcp = _mm256_set1_ps((float)(K+.8)/sum);
      for (j=0;j<N;j+=8)
      {
         __m256 x8 = _mm256_loadu_ps(&X[j]);
         __m256i i8 = _mm256_cvttps_epi32(_mm256_mul_ps(x8, rcp));
         __m256 y8 = _mm256_cvtepi32_ps(i8);
         pulses = _mm256_add_epi32(pulses, i8);
         _mm256_storeu_si256((__m256i*)(void*)&iy8[j], i8);
         xy8 = _mm256_fmadd_ps(x8, y8, xy8);
         yy8 = _mm256_fmadd_ps(y8, y8, yy8);
         /* double the y[] vector so we don't have to do it in the search loop. */
         _mm256_storeu_ps(&y[j], _mm256_add_ps(y8, y8));
      }
      p4 = _mm_add_epi32(_mm256_castsi256_si128(pulses), _mm256_extracti128_si256(pulses, 1));
      p4 = _mm_add_epi32(p4, _mm_shuffle_epi32(p4, _MM_SHUFFLE(1, 0, 3, 2)));
      p4 = _mm_add_epi32(p4, _mm_shuffle_epi32(p4, _MM_SHUFFLE(2, 3, 0, 1)));
      pulsesLeft -= _mm_cvtsi128_si32(p4);
      /* [xy, yy, xy, yy] */
      xy8 = _mm256_hadd_ps(xy8, yy8);
      s4 = _mm_add_ps(_mm256_castps256_ps128(xy8), _mm256_extractf128_ps(xy8, 1));
      s4 = _mm_hadd_ps(s4, s4);
      xy = _mm_cvtss_f32(s4);
      yy = _mm_cvtss_f32(_mm_shuffle_ps(s4, s4, 0x55));
   }
   for (j=N;j<N+7;j++) { X[j] = -100; y[j] = 100; }
   celt_sig_assert(pulsesLeft>=0);

   /* This should never happen, but just in case it does (e.g. on silence)
      we fill the first bin with pulses. */
   if (pulsesLeft > N+3)
   {
      opus_val16 tmp = (opus_val16)pulsesLeft;
      yy = MAC16_16(yy, tmp, tmp);
      yy = MAC16_16(yy, tmp, y[0]);
      iy8[0] += pulsesLeft;
      pulsesLeft=0;
   }

   for (i=0;i<pulsesLeft;i++)
   {
      int best_id;
      __m256 xy8, yy8;
      __m256i most, count;
      __m128i m4;
      /* The squared magnitude term gets added anyway, so we might as well
         add it outside the loop */
      yy = ADD16(yy, 1);
      xy8 = _mm256_set1_ps(xy);
      yy8 = _mm256_set1_ps(yy);
      most = _mm256_setzero_si256();
      count = firsts;
      for (j=0;j<N;j+=8)
      {
         __m256 r8 = _mm256_mul_ps(_mm256_add_ps(_mm256_loadu_ps(&X[j]), xy8),
               _mm256_rsqrt_ps(_mm256_add_ps(_mm256_loadu_ps(&y[j]), yy8)));
         /* Positive numbers have the order of their bits. The lowest eight mean
            nothing after an estimate that is good for twelve, so the position
            takes their place and comes along with the largest value. */
         most = _mm256_max_epi32(most, _mm256_or_si256(count,
               _mm256_andnot_si256(low, _mm256_castps_si256(r8))));
         count = _mm256_add_epi32(count, eights);
      }
      m4 = _mm_max_epi32(_mm256_castsi256_si128(most), _mm256_extracti128_si256(most, 1));
      m4 = _mm_max_epi32(m4, _mm_shuffle_epi32(m4, _MM_SHUFFLE(1, 0, 3, 2)));
      m4 = _mm_max_epi32(m4, _mm_shuffle_epi32(m4, _MM_SHUFFLE(2, 3, 0, 1)));
      best_id = _mm_cvtsi128_si32(m4)&0xff;

      /* Updating the sums of the new pulse(s) */
      xy = ADD32(xy, EXTEND32(X[best_id]));
      /* We're multiplying y[j] by two so we don't have to do it here */
      yy = ADD16(yy, y[best_id]);

      /* Only now that we've made the final choice, update y/iy */
      /* Multiplying y[j] by 2 so we don't have to do it everywhere else */
      {
         /* Written the way it is read next: the processor cannot hand a part
            of a vector over before it is in the cache. */
         static const float two[16] = {0, 0, 0, 0, 0, 0, 0, 2};
         float *y8 = &y[best_id&~7];
         _mm256_storeu_ps(y8, _mm256_add_ps(_mm256_loadu_ps(y8),
               _mm256_loadu_ps(two+7-(best_id&7))));
      }
      iy8[best_id]++;
   }

   /* Put the original sign back */
   for (j=0;j<N-7;j+=8)
   {
      __m256i s8 = _mm256_srai_epi32(_mm256_castps_si256(_mm256_loadu_ps(&_X[j])), 31);
      __m256i i8 = _mm256_loadu_si256((const __m256i*)(const void*)&iy8[j]);
      _mm256_storeu_si256((__m256i*)(void*)&iy[j], _mm256_xor_si256(_mm256_add_epi32(i8, s8), s8));
   }
   for (;j<N;j++)
      iy[j] = _X[j] < 0 ? -iy8[j] : iy8[j];
   RESTORE_STACK;
   return yy;
}

#else

opus_val16 op_pvq_search_sse2(celt_norm *_X, int *iy, int K, int N, int arch)
{
   int i, j;
   int pulsesLeft;
   float xy, yy;
   VARDECL(celt_norm, y);
   VARDECL(celt_norm, X);
   VARDECL(float, signy);
   __m128 signmask;
   __m128 sums;
   __m128i fours;
   SAVE_STACK;

   (void)arch;
   /* All bits set to zero, except for the sign bit. */
   signmask = _mm_set_ps1(-0.f);
   fours = _mm_set_epi32(4, 4, 4, 4);
   ALLOC(y, N+3, celt_norm);
   ALLOC(X, N+3, celt_norm);
   ALLOC(signy, N+3, float);

   OPUS_COPY(X, _X, N);
   X[N] = X[N+1] = X[N+2] = 0;
   sums = _mm_setzero_ps();
   for (j=0;j<N;j+=4)
   {
      __m128 x4, s4;
      x4 = _mm_loadu_ps(&X[j]);
      s4 = _mm_cmplt_ps(x4, _mm_setzero_ps());
      /* Get rid of the sign */
      x4 = _mm_andnot_ps(signmask, x4);
      sums = _mm_add_ps(sums, x4);
      /* Clear y and iy in case we don't do the projection. */
      _mm_storeu_ps(&y[j], _mm_setzero_ps());
      _mm_storeu_si128((__m128i*)(void*)&iy[j], _mm_setzero_si128());
      _mm_storeu_ps(&X[j], x4);
      _mm_storeu_ps(&signy[j], s4);
   }
   sums = _mm_add_ps(sums, _mm_shuffle_ps(sums, sums, _MM_SHUFFLE(1, 0, 3, 2)));
   sums = _mm_add_ps(sums, _mm_shuffle_ps(sums, sums, _MM_SHUFFLE(2, 3, 0, 1)));

   xy = yy = 0;

   pulsesLeft = K;

   /* Do a pre-search by projecting on the pyramid */
   if (K > (N>>1))
   {
      __m128i pulses_sum;
      __m128 yy4, xy4;
      __m128 rcp4;
      opus_val32 sum = _mm_cvtss_f32(sums);
      /* If X is too small, just replace it with a pulse at 0 */
      /* Prevents infinities and NaNs from causing too many pulses
         to be allocated. 64 is an approximation of infinity here. */
      if (!(sum > EPSILON && sum < 64))
      {
         X[0] = QCONST16(1.f,14);
         j=1; do
            X[j]=0;
         while (++j<N);
         sums = _mm_set_ps1(1.f);
      }
      /* Using K+e with e < 1 guarantees we cannot get more than K pulses. */
      rcp4 = _mm_mul_ps(_mm_set_ps1((float)(K+.8)), _mm_rcp_ps(sums));
      xy4 = yy4 = _mm_setzero_ps();
      pulses_sum = _mm_setzero_si128();
      for (j=0;j<N;j+=4)
      {
         __m128 rx4, x4, y4;
         __m128i iy4;
         x4 = _mm_loadu_ps(&X[j]);
         rx4 = _mm_mul_ps(x4, rcp4);
         iy4 = _mm_cvttps_epi32(rx4);
         pulses_sum = _mm_add_epi32(pulses_sum, iy4);
         _mm_storeu_si128((__m128i*)(void*)&iy[j], iy4);
         y4 = _mm_cvtepi32_ps(iy4);
         xy4 = _mm_add_ps(xy4, _mm_mul_ps(x4, y4));
         yy4 = _mm_add_ps(yy4, _mm_mul_ps(y4, y4));
         /* double the y[] vector so we don't have to do it in the search loop. */
         _mm_storeu_ps(&y[j], _mm_add_ps(y4, y4));
      }
      pulses_sum = _mm_add_epi32(pulses_sum, _mm_shuffle_epi32(pulses_sum, _MM_SHUFFLE(1, 0, 3, 2)));
      pulses_sum = _mm_add_epi32(pulses_sum, _mm_shuffle_epi32(pulses_sum, _MM_SHUFFLE(2, 3, 0, 1)));
      pulsesLeft -= _mm_cvtsi128_si32(pulses_sum);
      xy4 = _mm_add_ps(xy4, _mm_shuffle_ps(xy4, xy4, _MM_SHUFFLE(1, 0, 3, 2)));
      xy4 = _mm_add_ps(xy4, _mm_shuffle_ps(xy4, xy4, _MM_SHUFFLE(2, 3, 0, 1)));
      xy = _mm_cvtss_f32(xy4);
      yy4 = _mm_add_ps(yy4, _mm_shuffle_ps(yy4, yy4, _MM_SHUFFLE(1, 0, 3, 2)));
      yy4 = _mm_add_ps(yy4, _mm_shuffle_ps(yy4, yy4, _MM_SHUFFLE(2, 3, 0, 1)));
      yy = _mm_cvtss_f32(yy4);
   }
   X[N] = X[N+1] = X[N+2] = -100;
   y[N] = y[N+1] = y[N+2] = 100;
   celt_sig_assert(pulsesLeft>=0);

   /* This should never happen, but just in case it does (e.g. on silence)
      we fill the first bin with pulses. */
   if (pulsesLeft > N+3)
   {
      opus_val16 tmp = (opus_val16)pulsesLeft;
      yy = MAC16_16(yy, tmp, tmp);
      yy = MAC16_16(yy, tmp, y[0]);
      iy[0] += pulsesLeft;
      pulsesLeft=0;
   }

   for (i=0;i<pulsesLeft;i++)
   {
      int best_id;
      __m128 xy4, yy4;
      __m128 max, max2;
      __m128i count;
      __m128i pos;
      /* The squared magnitude term gets added anyway, so we might as well
         add it outside the loop */
      yy = ADD16(yy, 1);
      xy4 = _mm_load1_ps(&xy);
      yy4 = _mm_load1_ps(&yy);
      max = _mm_setzero_ps();
      pos = _mm_setzero_si128();
      count = _mm_set_epi32(3, 2, 1, 0);
      for (j=0;j<N;j+=4)
      {
         __m128 x4, y4, r4;
         x4 = _mm_loadu_ps(&X[j]);
         y4 = _mm_loadu_ps(&y[j]);
         x4 = _mm_add_ps(x4, xy4);
         y4 = _mm_add_ps(y4, yy4);
         y4 = _mm_rsqrt_ps(y4);
         r4 = _mm_mul_ps(x4, y4);
         /* Update the index of the max. */
         pos = _mm_max_epi16(pos, _mm_and_si128(count, _mm_castps_si128(_mm_cmpgt_ps(r4, max))));
         /* Update the max. */
         max = _mm_max_ps(max, r4);
         /* Update the indices (+4) */
         count = _mm_add_epi32(count, fours);
      }
      /* Horizontal max */
      max2 = _mm_max_ps(max, _mm_shuffle_ps(max, max, _MM_SHUFFLE(1, 0, 3, 2)));
      max2 = _mm_max_ps(max2, _mm_shuffle_ps(max2, max2, _MM_SHUFFLE(2, 3, 0, 1)));
      /* Now that max2 contains the max at all positions, look at which value(s) of the
         partial max is equal to the global max. */
      pos = _mm_and_si128(pos, _mm_castps_si128(_mm_cmpeq_ps(max, max2)));
      pos = _mm_max_epi16(pos, _mm_unpackhi_epi64(pos, pos));
      pos = _mm_max_epi16(pos, _mm_shufflelo_epi16(pos, _MM_SHUFFLE(1, 0, 3, 2)));
      best_id = _mm_cvtsi128_si32(pos);

      /* Updating the sums of the new pulse(s) */
      xy = ADD32(xy, EXTEND32(X[best_id]));
      /* We're multiplying y[j] by two so we don't have to do it here */
      yy = ADD16(yy, y[best_id]);

      /* Only now that we've made the final choice, update y/iy */
      /* Multiplying y[j] by 2 so we don't have to do it everywhere else */
      y[best_id] += 2;
      iy[best_id]++;
   }

   /* Put the original sign back */
   for (j=0;j<N;j+=4)
   {
      __m128i y4;
      __m128i s4;
      y4 = _mm_loadu_si128((__m128i*)(void*)&iy[j]);
      s4 = _mm_castps_si128(_mm_loadu_ps(&signy[j]));
      y4 = _mm_xor_si128(_mm_add_epi32(y4, s4), s4);
      _mm_storeu_si128((__m128i*)(void*)&iy[j], y4);
   }
   RESTORE_STACK;
   return yy;
}

#endif /* AVX2 and FMA */

#endif
