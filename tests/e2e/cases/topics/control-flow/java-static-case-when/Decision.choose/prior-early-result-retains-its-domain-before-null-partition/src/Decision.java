import normalizer.intrinsics.N;

class Box { int value; }
class Decision {
    static int choose(@N.Nullable Box box, boolean early) {
        if (early) return 20;
        if (box != null && box.value >= 2) return 5;
        if (box == null) return 3;
        return 9;
    }
}
