import normalizer.intrinsics.N;
record Task(boolean enabled, int sequence) {}

class TaskBatch {
    static int complete(Task[] left, Task[] right) {
        int matching;
        /* @normalizer-ir
           matching = count from [0, N.min(N.length(left), N.length(right))) as i
               where left[i].enabled == right[i].enabled and left[i].sequence < right[i].sequence
        */
        return matching;
    }
}
