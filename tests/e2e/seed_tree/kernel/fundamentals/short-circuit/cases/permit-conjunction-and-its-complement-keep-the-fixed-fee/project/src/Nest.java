import normalizer.intrinsics.N;

class Permits { native boolean allows(int amount); }

class Nest {
    static final Nest INSTANCE = new Nest(new Permits());
    @N.External private final Permits permits;
    Nest(Permits permits) { this.permits = permits; }

    int run(boolean timed, boolean express, int amount) {
        boolean permitted = permits.allows(amount);
        boolean ready = timed ? N.currentTimeMillis() > amount : permitted && express;
        if (ready && permitted) return 10;
        if (!ready || !permitted) return 10;
        return 30;
    }
}
