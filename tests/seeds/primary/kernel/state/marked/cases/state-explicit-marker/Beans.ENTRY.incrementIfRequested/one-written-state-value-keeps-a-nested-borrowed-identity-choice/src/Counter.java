import normalizer.intrinsics.N;

class Box { int value; }
class Counter {
    @N.EntryState int status;

    int incrementIfRequested(boolean enabled, Box left, Box right) {
        int next = 0;
        if (enabled) {
            if (left == right) next = 3;
            else next = 4;
        } else {
            next = 5;
        }
        status = next;
        return status;
    }
}
class Beans { static final Counter ENTRY = new Counter(); }
