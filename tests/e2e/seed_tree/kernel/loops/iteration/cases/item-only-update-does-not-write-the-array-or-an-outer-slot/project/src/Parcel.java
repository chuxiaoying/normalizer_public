class Parcel {
    static int run(int original) {
        int[] collected = {original, 4};
        for (int item : collected) {
            item = item + 2;
        }
        return collected[0];
    }
}
