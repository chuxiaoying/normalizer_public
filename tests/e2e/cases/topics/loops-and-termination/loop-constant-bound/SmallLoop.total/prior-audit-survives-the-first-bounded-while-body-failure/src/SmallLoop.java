import normalizer.intrinsics.N;
class Audit { native void note(int code); }
class SmallLoop {
    static final SmallLoop INSTANCE = new SmallLoop(new Audit());
    @N.External private final Audit audit;
    SmallLoop(Audit audit) { this.audit = audit; }
    static int total(int code) { return INSTANCE.process(code); }
    int process(int code) {
        audit.note(code);
        int[] values = new int[0];
        int i = 0;
        int tmp = 0;
        while (i < 2) {
            tmp = values[i];
            i++;
        }
        return tmp;
    }
}
