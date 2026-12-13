package com.swipeglide

import android.app.Activity
import android.os.Bundle
import android.view.View

/** Экран-помощник: интерфейс строится в Rust (rust/src/settings.rs), здесь только оболочка. */
class SettingsActivity : Activity(), View.OnClickListener {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Native.settingsCreate(this)
    }

    override fun onClick(v: View) {
        Native.settingsClick(this, v.id)
    }
}
