class Slots {
    static int transfer() {
        int[] target = {1};
        long[] replacement = {2};
        if (false) {
            return (target = replacement)[0];
        }
        return target[0];
    }
}
