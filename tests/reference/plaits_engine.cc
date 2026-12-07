// Compile from the pinned source with -DTEST -I. and link the engine's .cc,
// plaits/resources.cc, stmlib/utils/random.cc and stmlib/dsp/units.cc.
// Set ENGINE and ENGINE_HEADER for other engines. For Swarm set MAIN_LIMITER_GAIN=3.
// Each row is one stereo pair before the positive output gain.
#include <cstdio>
#include <initializer_list>
#ifndef ENGINE
#define ENGINE plaits::WaveshapingEngine
#define ENGINE_HEADER "plaits/dsp/engine/waveshaping_engine.h"
#endif
#include ENGINE_HEADER
#include "stmlib/dsp/limiter.h"

// Pass any argument to strike at sample 0 and 180 of each segment.
int main(int argc, char**) {
  static ENGINE engine;
  alignas(16) static char memory[65536];
  stmlib::BufferAllocator allocator(memory, sizeof(memory));
  engine.Init(&allocator);
#ifdef TEST_SIX_OP
  engine.LoadUserData(plaits::fm_patches_table[TEST_SIX_OP]);
#else
  engine.LoadUserData(nullptr);
#endif
  engine.Reset();
#ifdef TEST_CHIP
  if (argc>1) engine.set_envelope_shape(0.0f);
#endif
#ifdef TEST_SPEECH
  engine.set_prosody_amount(argc>1 ? 0.7f : 0.0f);
  engine.set_speed(argc>1 ? -0.3f : 0.0f);
#endif
  stmlib::Limiter main_limiter;
  main_limiter.Init();
#ifdef TEST_SIX_OP
  float controls[32][4];
  for (int i=0; i<32; ++i) {
    controls[i][0]=float(45+12*(i%4));
    controls[i][1]=(float(i)+0.5f)/(32.0f*1.02f);
    controls[i][2]=float((i*7)%13)/12.0f;
    controls[i][3]=float((i*3)%11)/10.0f;
  }
#else
  const float controls[][4] = {
#ifdef TEST_SPEECH
    {57, 0, 0.68f, 0.37f}, {69, 0.165f, 0.17f, 0.99f},
    {57, 0.28f, 0.5f, 0.75f}, {69, 0.37f, 0.7f, 0.3f},
    {57, 0.49f, 0.75f, 0.2f}, {69, 0.60f, 0.5f, 1},
    {57, 0.70f, 0.1f, 0.75f}, {81, 0.81f, 0.42f, 0.05f},
    {69, 0.98f, 0.85f, 0.94f},
#elif defined(TEST_PARTICLES)
    {57, 0.15f, 0.95f, 0.05f}, {69, 0.98f, 0.85f, 0.02f},
    {117, 0.2f, 1, 0.8f}, {81, 0.59f, 0.42f, 0.1f},
#else
    {57, 0.15f, 0, 0}, {69, 0.98f, 0.85f, 1},
    {117, 0.2f, 1, 0.8f}, {81, 0.59f, 0.42f, 0.65f},
#endif
  };
#endif
#ifdef TEST_SPEECH
  const int length=12288, indices[]={0,11,103,383,1201,4803,9191,12287};
#elif defined(TEST_SIX_OP)
  const int length=1536, indices[]={48,89,197,381,600,875,1206,1532};
#elif defined(TEST_PARTICLES)
  const int length=3840, indices[]={0,5,11,45,383,1023,2801,3839};
#else
  const int length=384, indices[]={0,5,11,19,45,103,225,381};
#endif
  for (const auto& c : controls) {
    plaits::EngineParameters p = {};
    p.trigger = plaits::TRIGGER_UNPATCHED;
    p.accent = 0.8f;
    p.note = c[0];
    p.harmonics = c[1];
    p.timbre = c[2];
    p.morph = c[3];
    float out[length], aux[length];
    bool enveloped = false;
    for (int i = 0; i < length; i += 12) {
      if (argc > 1) p.trigger = (i == 48 || i == 228) ? plaits::TRIGGER_RISING_EDGE | plaits::TRIGGER_HIGH : plaits::TRIGGER_LOW;
#ifdef TEST_SIX_OP
      if (argc>1) {
        const bool rise=i==48 || i==756;
        const bool high=(i>=48 && i<348) || (i>=756 && i<900);
        p.trigger=(rise ? plaits::TRIGGER_RISING_EDGE : 0) | (high ? plaits::TRIGGER_HIGH : 0);
      }
#endif
      engine.Render(p, out + i, aux + i, 12, &enveloped);
#ifdef MAIN_LIMITER_GAIN
      main_limiter.Process(MAIN_LIMITER_GAIN, out+i, 12);
#endif
    }
    for (int i : indices) {
      std::printf("%.9g %.9g\n", out[i], aux[i]);
    }
  }
}
