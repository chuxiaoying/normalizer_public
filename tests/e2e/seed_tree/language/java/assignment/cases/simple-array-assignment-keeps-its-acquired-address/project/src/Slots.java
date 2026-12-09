class Slots {
    static int transfer() {
        int[] original = {1, 2};
        int[] replacement = {3, 4};
        int[] target = original;
        int index = 0;
        target[index++] = (target = replacement)[index];
        return original[0] * 100 + target[0] * 10 + index;
    }
}
