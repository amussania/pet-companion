package app.petcompanion.anim

/** A clock the test moves on by hand. */
class HandClock(
    override var moving: Boolean = true,
) : StepClock {
    private var time = 5_000L
    private val waiting = mutableListOf<Pair<Long, Runnable>>()

    /** How many callbacks have not run yet. */
    val queued: Int get() = waiting.size

    override fun now(): Long = time

    override fun later(
        millis: Long,
        task: Runnable,
    ) {
        waiting += time + millis to task
    }

    override fun forget(task: Runnable) {
        waiting.removeAll { it.second === task }
    }

    /** Lets [millis] go by and runs whatever comes due, in order. */
    fun pass(millis: Long) {
        val end = time + millis
        while (true) {
            val next = waiting.filter { it.first <= end }.minByOrNull { it.first } ?: break
            waiting.remove(next)
            time = maxOf(time, next.first)
            next.second.run()
        }
        time = end
    }

    /** The phone was busy: [millis] go by and nothing could run. */
    fun stall(millis: Long) {
        time += millis
    }
}
