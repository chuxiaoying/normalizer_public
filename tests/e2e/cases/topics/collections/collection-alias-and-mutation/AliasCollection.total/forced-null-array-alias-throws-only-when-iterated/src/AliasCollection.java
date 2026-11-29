import normalizer.intrinsics.N;
class AliasCollection {
    static int total(boolean attempt, @N.Nullable int[] values) {
        int[] alias = values;
        if (!attempt) return 4;
        if (values == null) {
            int sum = 0;
            for (int value : alias) sum += value;
            return sum;
        }
        int sum = 0;
        for (int value : alias) sum += value;
        return sum;
    }
}
