import normalizer.intrinsics.N;

class Timing {
    static long run() {
        return new Stamp().read(N.currentTimeMillis());
    }
}

class Stamp {
    Stamp() {
        N.currentTimeMillis();
    }

    long read(long sample) {
        return sample;
    }
}
