import normalizer.intrinsics.N;
class RemoteFailure extends RuntimeException {}
class Checkpoints { native int read(int code) throws RemoteFailure; }
class ReceiptPick {
    static final ReceiptPick INSTANCE = new ReceiptPick(new Checkpoints());
    @N.External private final Checkpoints checkpoints;
    @N.EntryState int retained;
    ReceiptPick(Checkpoints checkpoints) { this.checkpoints = checkpoints; }
    int choose(int[] values, int backup) {
        int unused;
        /* @normalizer-ir unused = choose from values else backup */
        int saved = retained;
        try {
            int answer = checkpoints.read(saved);
            throw new RemoteFailure();
        } catch (RemoteFailure failure) {
            throw failure;
        }
    }
}
