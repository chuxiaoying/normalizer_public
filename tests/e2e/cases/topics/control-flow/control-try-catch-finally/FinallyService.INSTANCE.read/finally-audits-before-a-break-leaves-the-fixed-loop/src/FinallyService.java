import normalizer.intrinsics.N;

class Audit { native void send(int amount); }

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService(new Audit());
    @N.External private final Audit audit;
    FinallyService(Audit audit) { this.audit = audit; }

    int read(boolean stop) {
        int total = 0;
        for (int n = 0; n < 2; n++) {
            try {
                if (stop) break;
                total += 2;
            } finally {
                total += 1;
                audit.send(total);
            }
        }
        return total;
    }
}
