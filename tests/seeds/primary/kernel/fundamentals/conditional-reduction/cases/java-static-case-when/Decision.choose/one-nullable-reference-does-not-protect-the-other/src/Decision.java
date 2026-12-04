import normalizer.intrinsics.N;

class Box { int value; }
class Decision {
    static int choose(@N.Nullable Box request, @N.Nullable Box fallback) {
        if (request != null && request.value > 4) return 10;
        if (fallback == null) return 20;
        return 30;
    }
}
