package app.petcompanion.pet

import org.junit.Assert.assertEquals
import org.junit.Test

class MomentsAndCopyTest {
    @Test
    fun aMomentIsInWholeSecondsWithTheLocalOffset() {
        val moment = momentOf(1_766_400_000_999L, 19_800_000, true)
        assertEquals(1_766_400_000L, moment.nowUtc)
        assertEquals(19_800, moment.utcOffsetSecs)
        assertEquals(true, moment.doNotDisturb)
    }

    @Test
    fun namesAndValuesAreFilledIn() {
        assertEquals("Bruno wags.", fillIn("{pet_name} wags.", "Bruno"))
        assertEquals("Question 2 of 7", fillIn("Question {current} of {total}", "", "current" to "2", "total" to "7"))
    }

    @Test
    fun aNameThatLooksLikeAPlaceholderIsLeftAlone() {
        assertEquals("{count} days", fillIn("{pet_name} days", "{count}", "count" to "3"))
    }

    @Test
    fun copyKeysBecomeResourceNames() {
        assertEquals("pet_does_nap_in_favourite_spot_forever", resourceName("pet.does.nap_in_favourite_spot.forever"))
    }
}
