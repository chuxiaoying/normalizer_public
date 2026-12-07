import normalizer.intrinsics.N;
class Batch {
    static int firstId(int[] value, int header, int minimum) {
        if (value.length == 0) return -1;
        int result;
        /* @normalizer-ir
           result = first from [0, N.length(value)) as i
               where value[0] == header and value[i] > minimum
               yield value[i] else -1
        */
        return result;
    }
}
