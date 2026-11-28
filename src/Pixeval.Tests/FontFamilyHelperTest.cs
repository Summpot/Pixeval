using Avalonia.Media;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Utilities;
using Pixeval.Common;

namespace Pixeval.Tests;

[TestClass]
public sealed class FontFamilyHelperTest
{
    [TestMethod]
    public void NormalFontFamily_IsUsable()
    {
        Assert.IsTrue(FontFamilyHelper.IsUsable(new FontFamily("Anita Semi-squre")));
    }

    [TestMethod]
    [DataRow("Anita  Semi-squre")]
    [DataRow("Noto   Sans SC")]
    public void RepeatedWhitespaceFontFamily_RemainsUsable(string name)
    {
        // Avalonia 12.1.5 skips repeated whitespace when normalizing typeface names.
        // Such names must remain available instead of being discarded as invalid.
        Assert.IsTrue(FontFamilyHelper.IsUsable(new FontFamily(name)));
        Assert.AreEqual(name, FontFamilyHelper.Create(name)?.Name);
    }

    [TestMethod]
    public void EmptyFontFamily_IsRemovedFromFallbackList()
    {
        var fontFamily = FontFamilyHelper.Create(["", "  ", "Arial"]);

        Assert.IsNotNull(fontFamily);
        Assert.AreEqual("Arial", fontFamily.Name);
    }

    [TestMethod]
    [DataRow(null)]
    [DataRow("")]
    [DataRow(" \t ")]
    public void EmptyFontSetting_UsesTheDefaultFont(string? name) =>
        Assert.IsNull(FontFamilyHelper.Create(name));
}
