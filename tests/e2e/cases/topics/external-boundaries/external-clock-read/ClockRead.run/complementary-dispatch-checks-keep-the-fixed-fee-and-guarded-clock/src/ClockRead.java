import normalizer.intrinsics.N;

class ClockRead {
    static int run(boolean live, boolean scheduled, boolean staffed, boolean approved,
                   boolean funded, boolean stocked, boolean packed, boolean labeled,
                   boolean routed, boolean cleared, boolean released, int cutoff) {
        boolean ready = live ? N.currentTimeMillis() > cutoff : scheduled && staffed;
        if (ready && scheduled && staffed && approved && funded && stocked
                && packed && labeled && routed && cleared && released) return 10;
        if (!ready || !scheduled || !staffed || !approved || !funded || !stocked
                || !packed || !labeled || !routed || !cleared || !released) return 10;
        return 30;
    }
}
