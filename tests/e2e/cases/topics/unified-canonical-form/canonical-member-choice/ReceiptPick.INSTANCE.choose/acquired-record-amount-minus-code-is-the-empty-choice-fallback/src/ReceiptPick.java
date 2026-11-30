import normalizer.intrinsics.N;
class Quote { int amount; }
class Checkpoints { native Quote read(int code); }
class ReceiptPick {
    static final ReceiptPick INSTANCE = new ReceiptPick(new Checkpoints());
    @N.External private final Checkpoints checkpoints;
    ReceiptPick(Checkpoints checkpoints) { this.checkpoints = checkpoints; }
    int choose(int[] values, int code) {
        Quote quote = checkpoints.read(code);
        int fallback = quote.amount - code;
        int selected;
        /* @normalizer-ir selected = choose from values else fallback */
        return selected;
    }
}
