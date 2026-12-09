class LoopFailure extends RuntimeException {}
class SmallLoop {
    static int total() {
        int offset = 0;
        try {
            for (int i = 0; i < 3; i++, offset += i) {
                if (i == 1) throw new LoopFailure();
            }
        } catch (LoopFailure failure) {
            return offset;
        }
        return offset;
    }
}
