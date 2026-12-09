class Slots {
    static int transfer() {
        int[] original = {1, 2};
        int[] replacement = {3, 4};
        int[] target = original;
        int index = 2;
        try {
            target[index++] = (target = replacement)[0];
        } catch (ArrayIndexOutOfBoundsException ignored) {
            return original[0] * 100 + target[0] * 10 + index;
        }
        return 0;
    }
}
